use std::mem::size_of;

use helper_application::ports::DisplayPort;
use helper_domain::bot::WindowHandle;
use helper_domain::geometry::{MonitorInfo, VirtualPoint, VirtualRect};
use helper_domain::placement::resolve_monitor;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromPoint,
    MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFOEXW,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

pub struct Win32DisplayAdapter;

impl Win32DisplayAdapter {
    pub fn query_monitors() -> Vec<MonitorInfo> {
        let mut monitors: Vec<MonitorInfo> = Vec::new();
        unsafe {
            let ptr = &mut monitors as *mut Vec<MonitorInfo>;
            let _ = EnumDisplayMonitors(HDC::default(), None, Some(enum_monitor_cb), LPARAM(ptr as isize));
        }
        if monitors.is_empty() {
            monitors.push(MonitorInfo::default());
        }
        monitors
    }
}

impl DisplayPort for Win32DisplayAdapter {
    fn monitors(&self) -> Vec<MonitorInfo> {
        Self::query_monitors()
    }

    fn monitor_at(&self, point: VirtualPoint) -> Option<MonitorInfo> {
        let list = Self::query_monitors();
        resolve_monitor(point, &list).cloned()
    }

    fn refresh_hz_for_window(&self, hwnd: WindowHandle) -> f32 {
        unsafe {
            let hmon = MonitorFromWindow(HWND(hwnd.0 as *mut _), MONITOR_DEFAULTTONEAREST);
            if hmon.0.is_null() {
                return 60.0;
            }
            read_monitor_hz(hmon)
        }
    }
}

unsafe extern "system" fn enum_monitor_cb(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmon, &mut info.monitorInfo).as_bool() {
        let rc = info.monitorInfo.rcMonitor;
        let wa = info.monitorInfo.rcWork;
        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let refresh_hz = read_monitor_hz_from_info(&info);
        list.push(MonitorInfo {
            id: hmon.0 as u64,
            bounds: VirtualRect::new(rc.left, rc.top, rc.right, rc.bottom),
            work_area: VirtualRect::new(wa.left, wa.top, wa.right, wa.bottom),
            dpi: dpi_x.max(96),
            refresh_hz,
            is_primary: (info.monitorInfo.dwFlags & 1) != 0,
        });
    }
    BOOL(1)
}

unsafe fn read_monitor_hz(hmon: HMONITOR) -> f32 {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmon, &mut info.monitorInfo).as_bool() {
        return read_monitor_hz_from_info(&info);
    }
    60.0
}

unsafe fn read_monitor_hz_from_info(info: &MONITORINFOEXW) -> f32 {
    let mut dev = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    if EnumDisplaySettingsW(
        PCWSTR(info.szDevice.as_ptr()),
        ENUM_CURRENT_SETTINGS,
        &mut dev,
    )
    .as_bool()
        && dev.dmDisplayFrequency >= 24
    {
        return dev.dmDisplayFrequency as f32;
    }
    60.0
}

pub fn monitor_from_point(pt: VirtualPoint) -> MonitorInfo {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: pt.x, y: pt.y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info.monitorInfo).as_bool() {
            let rc = info.monitorInfo.rcMonitor;
            let wa = info.monitorInfo.rcWork;
            let mut dpi_x: u32 = 96;
            let mut dpi_y: u32 = 96;
            let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let hz = read_monitor_hz_from_info(&info);
            return MonitorInfo {
                id: hmon.0 as u64,
                bounds: VirtualRect::new(rc.left, rc.top, rc.right, rc.bottom),
                work_area: VirtualRect::new(wa.left, wa.top, wa.right, wa.bottom),
                dpi: dpi_x.max(96),
                refresh_hz: hz,
                is_primary: (info.monitorInfo.dwFlags & 1) != 0,
            };
        }
    }
    MonitorInfo::default()
}
