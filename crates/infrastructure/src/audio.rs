use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use helper_application::ports::AudioControlPort;
use helper_domain::bot::{AudioStatus, SystemStatus};
use windows::core::GUID;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_AUDIO_UPDATE: u32 = WM_APP + 14;
pub const WM_APP_SYSTEM_STATUS: u32 = WM_APP + 15;

const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

enum AudioCmd {
    SetVolume(f32),
    AdjustVolume(f32),
    ToggleMute,
}

/// Win32 WASAPI master volume/peak monitor + system clock & battery monitor.
pub struct WasapiAudioAdapter {
    audio: Arc<Mutex<AudioStatus>>,
    system: Arc<Mutex<SystemStatus>>,
    tx_cmd: std::sync::mpsc::Sender<AudioCmd>,
}

struct EndpointHandles {
    volume: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
    device_name: String,
}

impl WasapiAudioAdapter {
    pub fn start(notify_hwnd: HWND) -> Self {
        let audio = Arc::new(Mutex::new(AudioStatus::default()));
        let system = Arc::new(Mutex::new(unsafe { read_system_status() }));
        let audio_bg = Arc::clone(&audio);
        let system_bg = Arc::clone(&system);
        let notify_raw = notify_hwnd.0 as isize;
        let (tx_cmd, rx_cmd) = std::sync::mpsc::channel::<AudioCmd>();

        thread::Builder::new()
            .name("audio-monitor".to_string())
            .stack_size(256 * 1024)
            .spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

                let mut endpoint = open_default_endpoint();
                let mut last_audio = read_audio_status(endpoint.as_ref());
                if let Ok(mut g) = audio_bg.lock() {
                    *g = last_audio.clone();
                }
                post_msg(notify_raw, WM_APP_AUDIO_UPDATE);

                let mut last_sys = read_system_status();
                if let Ok(mut g) = system_bg.lock() {
                    *g = last_sys.clone();
                }
                post_msg(notify_raw, WM_APP_SYSTEM_STATUS);

                let mut last_sys_poll = Instant::now();
                let mut last_endpoint_retry = Instant::now();

                loop {
                    match rx_cmd.recv_timeout(Duration::from_millis(80)) {
                        Ok(cmd) => {
                            if endpoint.is_none() {
                                endpoint = open_default_endpoint();
                            }
                            if let Some(ep) = endpoint.as_ref() {
                                apply_audio_cmd(&ep.volume, cmd);
                            }
                            let current = read_audio_status(endpoint.as_ref());
                            if let Ok(mut g) = audio_bg.lock() {
                                *g = current.clone();
                            }
                            last_audio = current;
                            post_msg(notify_raw, WM_APP_AUDIO_UPDATE);
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            if endpoint.is_none()
                                && last_endpoint_retry.elapsed() >= Duration::from_secs(2)
                            {
                                endpoint = open_default_endpoint();
                                last_endpoint_retry = Instant::now();
                            }

                            let mut poll_ok = false;
                            if let Some(ep) = endpoint.as_ref() {
                                if let Some(current) = try_read_audio_status(ep) {
                                    poll_ok = true;
                                    let changed = (current.volume - last_audio.volume).abs() > 0.005
                                        || current.muted != last_audio.muted
                                        || (current.peak_level - last_audio.peak_level).abs()
                                            > 0.025
                                        || current.device_name != last_audio.device_name;
                                    if changed {
                                        if let Ok(mut g) = audio_bg.lock() {
                                            *g = current.clone();
                                        }
                                        last_audio = current;
                                        post_msg(notify_raw, WM_APP_AUDIO_UPDATE);
                                    }
                                }
                            }
                            if endpoint.is_some() && !poll_ok {
                                // Default endpoint may have been disconnected or switched; re-acquire.
                                endpoint = open_default_endpoint();
                                last_endpoint_retry = Instant::now();
                            }

                            if last_sys_poll.elapsed() >= Duration::from_secs(1) {
                                last_sys_poll = Instant::now();
                                let current_sys = read_system_status();
                                if current_sys != last_sys {
                                    if let Ok(mut g) = system_bg.lock() {
                                        *g = current_sys.clone();
                                    }
                                    last_sys = current_sys;
                                    post_msg(notify_raw, WM_APP_SYSTEM_STATUS);
                                }
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .ok();

        Self {
            audio,
            system,
            tx_cmd,
        }
    }

    pub fn current_system_status(&self) -> SystemStatus {
        self.system.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl AudioControlPort for WasapiAudioAdapter {
    fn current_audio(&self) -> AudioStatus {
        self.audio.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn set_volume(&self, level: f32) {
        let _ = self.tx_cmd.send(AudioCmd::SetVolume(level.clamp(0.0, 1.0)));
    }

    fn adjust_volume(&self, delta: f32) {
        let _ = self.tx_cmd.send(AudioCmd::AdjustVolume(delta));
    }

    fn toggle_mute(&self) {
        let _ = self.tx_cmd.send(AudioCmd::ToggleMute);
    }
}

unsafe fn post_msg(hwnd_raw: isize, msg: u32) {
    let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg, WPARAM(0), LPARAM(0));
}

unsafe fn open_default_endpoint() -> Option<EndpointHandles> {
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .ok()?;
    let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
    let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None).ok()?;

    let mut device_name = "Audio".to_string();
    if let Ok(store) = device.OpenPropertyStore(STGM_READ) {
        if let Ok(prop) = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) {
            let raw = prop.to_string();
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                device_name = shorten_device_name(trimmed);
            }
        }
    }

    Some(EndpointHandles {
        volume,
        meter,
        device_name,
    })
}

fn shorten_device_name(name: &str) -> String {
    let base = name
        .split('(')
        .next()
        .unwrap_or(name)
        .trim();
    let src = if base.is_empty() { name } else { base };
    let mut out: String = src.chars().take(18).collect();
    if src.chars().count() > 18 {
        out.push('…');
    }
    out
}

unsafe fn apply_audio_cmd(vol: &IAudioEndpointVolume, cmd: AudioCmd) {
    match cmd {
        AudioCmd::SetVolume(level) => {
            let target = level.clamp(0.0, 1.0);
            let _ = vol.SetMasterVolumeLevelScalar(target, std::ptr::null());
            if target > 0.005 {
                let _ = vol.SetMute(BOOL(0), std::ptr::null());
            }
        }
        AudioCmd::AdjustVolume(delta) => {
            if let Ok(cur) = vol.GetMasterVolumeLevelScalar() {
                let next = (cur + delta).clamp(0.0, 1.0);
                let _ = vol.SetMasterVolumeLevelScalar(next, std::ptr::null());
                if delta > 0.0 {
                    let _ = vol.SetMute(BOOL(0), std::ptr::null());
                }
            }
        }
        AudioCmd::ToggleMute => {
            if let Ok(muted) = vol.GetMute() {
                let next = if muted.as_bool() { BOOL(0) } else { BOOL(1) };
                let _ = vol.SetMute(next, std::ptr::null());
            }
        }
    }
}

unsafe fn try_read_audio_status(ep: &EndpointHandles) -> Option<AudioStatus> {
    let volume = ep.volume.GetMasterVolumeLevelScalar().ok()?.clamp(0.0, 1.0);
    let muted = ep.volume.GetMute().ok().is_some_and(|b| b.as_bool());
    let peak_level = if muted {
        0.0
    } else {
        ep.meter.GetPeakValue().unwrap_or(0.0).clamp(0.0, 1.0)
    };
    Some(AudioStatus {
        volume,
        muted,
        peak_level,
        device_name: ep.device_name.clone(),
    })
}

unsafe fn read_audio_status(ep: Option<&EndpointHandles>) -> AudioStatus {
    ep.and_then(|e| try_read_audio_status(e)).unwrap_or_default()
}

unsafe fn read_system_status() -> SystemStatus {
    let lt = GetLocalTime();
    let mut pwr = SYSTEM_POWER_STATUS::default();
    let (battery_percent, is_charging) = if GetSystemPowerStatus(&mut pwr).is_ok() {
        let pct = if pwr.BatteryLifePercent <= 100 && pwr.BatteryFlag != 128 {
            Some(pwr.BatteryLifePercent)
        } else {
            None
        };
        let charging = pwr.ACLineStatus == 1;
        (pct, charging)
    } else {
        (None, false)
    };

    SystemStatus {
        hour: (lt.wHour as u8).min(23),
        minute: (lt.wMinute as u8).min(59),
        battery_percent,
        is_charging,
    }
}
