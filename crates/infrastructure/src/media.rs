use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use helper_application::ports::MediaSessionPort;
use helper_domain::bot::{extract_dominant_tint_bgra, MediaPlaybackInfo};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_MEDIA_UPDATE: u32 = WM_APP + 12;

#[derive(Clone)]
pub struct ThumbnailBitmap {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Multi-session WinRT SMTC media monitor, thumbnail decoder, timeline seeker, and transport controller.
pub struct SmtcMediaAdapter {
    snapshot: Arc<Mutex<MediaPlaybackInfo>>,
    thumbnail: Arc<Mutex<Option<ThumbnailBitmap>>>,
    tx_cmd: std::sync::mpsc::Sender<MediaCmd>,
}

enum MediaCmd {
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    SeekToSecs(f64),
    RefreshNow,
}

struct SessionRead {
    info: MediaPlaybackInfo,
    thumb: Option<ThumbnailBitmap>,
    session: Option<GlobalSystemMediaTransportControlsSession>,
    source_id: String,
    start_ticks: i64,
}

impl SmtcMediaAdapter {
    pub fn start(notify_hwnd: HWND) -> Self {
        let snapshot = Arc::new(Mutex::new(MediaPlaybackInfo::default()));
        let thumbnail = Arc::new(Mutex::new(None));
        let snapshot_bg = Arc::clone(&snapshot);
        let thumbnail_bg = Arc::clone(&thumbnail);
        let notify_raw = notify_hwnd.0 as isize;
        let (tx_cmd, rx_cmd) = std::sync::mpsc::channel::<MediaCmd>();
        let tx_events = tx_cmd.clone();

        thread::Builder::new()
            .name("smtc-monitor".to_string())
            .stack_size(384 * 1024)
            .spawn(move || {
                unsafe {
                    let _ = RoInitialize(RO_INIT_MULTITHREADED);
                }
                let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                else {
                    return;
                };
                let Ok(manager) = op.get() else {
                    return;
                };

                let tx1 = tx_events.clone();
                let _ = manager.CurrentSessionChanged(&TypedEventHandler::<
                    GlobalSystemMediaTransportControlsSessionManager,
                    CurrentSessionChangedEventArgs,
                >::new(move |_, _| {
                    let _ = tx1.send(MediaCmd::RefreshNow);
                    Ok(())
                }));

                let tx2 = tx_events.clone();
                let _ = manager.SessionsChanged(&TypedEventHandler::<
                    GlobalSystemMediaTransportControlsSessionManager,
                    SessionsChangedEventArgs,
                >::new(move |_, _| {
                    let _ = tx2.send(MediaCmd::RefreshNow);
                    Ok(())
                }));

                let mut attached_id = String::new();
                let mut attached_session: Option<GlobalSystemMediaTransportControlsSession> = None;
                let mut last_title = String::new();
                let mut last_posted_info = MediaPlaybackInfo::default();
                let mut last_posted_has_thumb = false;
                let mut last_start_ticks: i64;
                let mut thumb_retries_left: u8 = 0;
                let mut force_post = true;

                loop {
                    let read = read_best_session(&manager);
                    last_start_ticks = read.start_ticks;

                    // Attach event listeners whenever the winning session changes.
                    if let Some(sess) = read.session.as_ref() {
                        if read.source_id != attached_id || attached_session.is_none() {
                            attached_id = read.source_id.clone();
                            attach_session_events(sess, &tx_events);
                            attached_session = Some(sess.clone());
                        }
                    } else {
                        attached_id.clear();
                        attached_session = None;
                    }

                    // Track title change -> arm delayed retries in case Chrome delivers thumbnail slightly later.
                    if read.info.title != last_title {
                        last_title = read.info.title.clone();
                        if !last_title.is_empty() && read.thumb.is_none() {
                            thumb_retries_left = 2;
                        } else {
                            thumb_retries_left = 0;
                        }
                    } else if read.thumb.is_some() {
                        thumb_retries_left = 0;
                    }

                    let has_thumb = read.thumb.is_some();
                    let metadata_changed = read.info.has_session != last_posted_info.has_session
                        || read.info.is_playing != last_posted_info.is_playing
                        || read.info.title != last_posted_info.title
                        || read.info.artist != last_posted_info.artist
                        || read.info.app_name != last_posted_info.app_name
                        || (read.info.duration_secs - last_posted_info.duration_secs).abs() > 0.5
                        || read.info.can_skip_prev != last_posted_info.can_skip_prev
                        || read.info.can_skip_next != last_posted_info.can_skip_next
                        || read.info.theme_tint != last_posted_info.theme_tint
                        || has_thumb != last_posted_has_thumb
                        || (read.info.position_secs - last_posted_info.position_secs).abs() > 1.5;

                    if force_post || metadata_changed {
                        force_post = false;
                        last_posted_info = read.info.clone();
                        last_posted_has_thumb = has_thumb;

                        if let Ok(mut guard) = snapshot_bg.lock() {
                            *guard = read.info;
                        }
                        if let Ok(mut tguard) = thumbnail_bg.lock() {
                            *tguard = read.thumb;
                        }
                        unsafe {
                            let _ = PostMessageW(
                                HWND(notify_raw as *mut _),
                                WM_APP_MEDIA_UPDATE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }

                    let wait_dur = if thumb_retries_left > 0 {
                        thumb_retries_left -= 1;
                        Duration::from_millis(350)
                    } else {
                        Duration::from_millis(1500)
                    };

                    match rx_cmd.recv_timeout(wait_dur) {
                        Ok(MediaCmd::TogglePlayPause) => {
                            let mut ok = false;
                            if let Some(sess) = select_control_session(&manager, &attached_session) {
                                if let Ok(op) = sess.TryTogglePlayPauseAsync() {
                                    ok = op.get().unwrap_or(false);
                                }
                            }
                            if !ok {
                                send_media_vk(VK_MEDIA_PLAY_PAUSE);
                            }
                            force_post = true;
                        }
                        Ok(MediaCmd::NextTrack) => {
                            let mut ok = false;
                            if let Some(sess) = select_control_session(&manager, &attached_session) {
                                if let Ok(op) = sess.TrySkipNextAsync() {
                                    ok = op.get().unwrap_or(false);
                                }
                            }
                            if !ok {
                                send_media_vk(VK_MEDIA_NEXT_TRACK);
                            }
                            force_post = true;
                        }
                        Ok(MediaCmd::PrevTrack) => {
                            let mut ok = false;
                            if let Some(sess) = select_control_session(&manager, &attached_session) {
                                if let Ok(op) = sess.TrySkipPreviousAsync() {
                                    ok = op.get().unwrap_or(false);
                                }
                            }
                            if !ok {
                                send_media_vk(VK_MEDIA_PREV_TRACK);
                            }
                            force_post = true;
                        }
                        Ok(MediaCmd::SeekToSecs(secs)) => {
                            if let Some(sess) = select_control_session(&manager, &attached_session) {
                                let offset_ticks = (secs.max(0.0) * 10_000_000.0).round() as i64;
                                let target_ticks = last_start_ticks.saturating_add(offset_ticks);
                                if let Ok(op) = sess.TryChangePlaybackPositionAsync(target_ticks) {
                                    let _ = op.get();
                                }
                            }
                            force_post = true;
                        }
                        Ok(MediaCmd::RefreshNow) => {
                            force_post = true;
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .ok();

        Self {
            snapshot,
            thumbnail,
            tx_cmd,
        }
    }

    pub fn current_thumbnail(&self) -> Option<ThumbnailBitmap> {
        self.thumbnail.lock().ok().and_then(|g| g.clone())
    }
}

impl MediaSessionPort for SmtcMediaAdapter {
    fn current_media(&self) -> MediaPlaybackInfo {
        self.snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn toggle_play_pause(&self) {
        let _ = self.tx_cmd.send(MediaCmd::TogglePlayPause);
    }

    fn next_track(&self) {
        let _ = self.tx_cmd.send(MediaCmd::NextTrack);
    }

    fn prev_track(&self) {
        let _ = self.tx_cmd.send(MediaCmd::PrevTrack);
    }

    fn seek_to_secs(&self, secs: f64) {
        let _ = self.tx_cmd.send(MediaCmd::SeekToSecs(secs));
    }
}

fn attach_session_events(
    session: &GlobalSystemMediaTransportControlsSession,
    tx: &std::sync::mpsc::Sender<MediaCmd>,
) {
    let tx_p = tx.clone();
    let _ = session.PlaybackInfoChanged(&TypedEventHandler::<
        GlobalSystemMediaTransportControlsSession,
        PlaybackInfoChangedEventArgs,
    >::new(move |_, _| {
        let _ = tx_p.send(MediaCmd::RefreshNow);
        Ok(())
    }));

    let tx_m = tx.clone();
    let _ = session.MediaPropertiesChanged(&TypedEventHandler::<
        GlobalSystemMediaTransportControlsSession,
        MediaPropertiesChangedEventArgs,
    >::new(move |_, _| {
        let _ = tx_m.send(MediaCmd::RefreshNow);
        Ok(())
    }));

    let tx_t = tx.clone();
    let _ = session.TimelinePropertiesChanged(&TypedEventHandler::<
        GlobalSystemMediaTransportControlsSession,
        TimelinePropertiesChangedEventArgs,
    >::new(move |_, _| {
        let _ = tx_t.send(MediaCmd::RefreshNow);
        Ok(())
    }));
}

fn select_control_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    attached: &Option<GlobalSystemMediaTransportControlsSession>,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    if let Some(sess) = read_best_session(manager).session {
        return Some(sess);
    }
    attached
        .clone()
        .or_else(|| manager.GetCurrentSession().ok())
}

fn read_best_session(manager: &GlobalSystemMediaTransportControlsSessionManager) -> SessionRead {
    let current_id = manager
        .GetCurrentSession()
        .ok()
        .and_then(|s| s.SourceAppUserModelId().ok())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();

    let mut best_score: i32 = -1;
    let mut best: Option<SessionRead> = None;

    if let Ok(sessions) = manager.GetSessions() {
        let count = sessions.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(sess) = sessions.GetAt(i) {
                let candidate = inspect_session(&sess);
                let mut score = 10;
                if candidate.info.is_playing {
                    score += 100;
                } else if candidate.is_paused_flag {
                    score += 40;
                }
                if !candidate.read.info.title.is_empty() {
                    score += 20;
                }
                if candidate.read.thumb.is_some() {
                    score += 10;
                }
                if !current_id.is_empty() && candidate.read.source_id == current_id {
                    score += 5;
                }
                if score > best_score {
                    best_score = score;
                    best = Some(candidate.read);
                }
            }
        }
    }

    if let Some(win) = best {
        return win;
    }

    if let Ok(sess) = manager.GetCurrentSession() {
        return inspect_session(&sess).read;
    }

    SessionRead {
        info: MediaPlaybackInfo::default(),
        thumb: None,
        session: None,
        source_id: String::new(),
        start_ticks: 0,
    }
}

struct InspectedSession {
    read: SessionRead,
    is_paused_flag: bool,
    info: MediaPlaybackInfo,
}

fn inspect_session(session: &GlobalSystemMediaTransportControlsSession) -> InspectedSession {
    let source_id = session
        .SourceAppUserModelId()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let app_name = friendly_app_name(&source_id);

    let playback_info = session.GetPlaybackInfo().ok();
    let status = playback_info.as_ref().and_then(|p| p.PlaybackStatus().ok());
    let is_playing = status == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let is_paused_flag =
        status == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused);

    let controls = playback_info.as_ref().and_then(|p| p.Controls().ok());
    let can_skip_prev = controls
        .as_ref()
        .and_then(|c| c.IsPreviousEnabled().ok())
        .unwrap_or(true);
    let can_skip_next = controls
        .as_ref()
        .and_then(|c| c.IsNextEnabled().ok())
        .unwrap_or(true);

    let props = session
        .TryGetMediaPropertiesAsync()
        .and_then(|op| op.get())
        .ok();
    let title = props
        .as_ref()
        .and_then(|p| p.Title().ok())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let artist = props
        .as_ref()
        .and_then(|p| p.Artist().ok())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();

    let thumb = props.as_ref().and_then(decode_smtc_thumbnail);
    let theme_tint = thumb
        .as_ref()
        .and_then(|t| extract_dominant_tint_bgra(&t.bgra, t.width, t.height));

    let (start_ticks, position_secs, duration_secs) = match session.GetTimelineProperties() {
        Ok(tl) => {
            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
            let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
            let dur_s = ((end - start).max(0) as f64) / 10_000_000.0;
            let pos_s = ((pos - start).max(0) as f64) / 10_000_000.0;
            (start, pos_s.min(dur_s.max(pos_s)), dur_s)
        }
        Err(_) => (0, 0.0, 0.0),
    };

    let info = MediaPlaybackInfo {
        has_session: true,
        is_playing,
        title,
        artist,
        app_name,
        position_secs,
        duration_secs,
        can_skip_prev,
        can_skip_next,
        theme_tint,
    };

    InspectedSession {
        read: SessionRead {
            info: info.clone(),
            thumb,
            session: Some(session.clone()),
            source_id,
            start_ticks,
        },
        is_paused_flag,
        info,
    }
}

fn friendly_app_name(app_id: &str) -> String {
    let lower = app_id.to_ascii_lowercase();
    if lower.contains("chrome") {
        "Chrome".to_string()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Edge".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("brave") {
        "Brave".to_string()
    } else if lower.contains("coccoc") {
        "Cốc Cốc".to_string()
    } else if lower.contains("opera") {
        "Opera".to_string()
    } else if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("vlc") {
        "VLC".to_string()
    } else if lower.contains("zune") || lower.contains("mediaplayer") {
        "Media Player".to_string()
    } else {
        let base = app_id
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(app_id)
            .split('!')
            .next()
            .unwrap_or(app_id)
            .trim_end_matches(".exe");
        if base.is_empty() {
            "Media".to_string()
        } else {
            base.chars().take(16).collect()
        }
    }
}

fn decode_smtc_thumbnail(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<ThumbnailBitmap> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as usize;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut bytes = vec![0u8; size];
    reader.ReadBytes(&mut bytes).ok()?;

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let wic_stream = wic.CreateStream().ok()?;
        wic_stream.InitializeFromMemory(&bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(
                &wic_stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let mut w = 0u32;
        let mut h = 0u32;
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let stride = w * 4;
        let mut bgra = vec![0u8; (stride * h) as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut bgra)
            .ok()?;
        Some(ThumbnailBitmap {
            width: w,
            height: h,
            bgra,
        })
    }
}

fn send_media_vk(vk: VIRTUAL_KEY) {
    unsafe {
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: Default::default(),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
