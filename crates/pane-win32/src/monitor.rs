use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HDC, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[derive(Debug, Clone, Copy)]
pub struct MonitorMetrics {
    pub handle: HMONITOR,
    pub rect: RECT,
    pub work_rect: RECT,
    pub dpi: u32,
    pub is_primary: bool,
}

impl MonitorMetrics {
    pub fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }

    pub fn height(&self) -> i32 {
        self.rect.bottom - self.rect.top
    }

    pub fn scale_factor(&self) -> f32 {
        (self.dpi.max(96) as f32) / 96.0
    }
}

pub fn enable_per_monitor_dpi_v2() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn dpi_for_window(hwnd: HWND) -> u32 {
    unsafe {
        let d = GetDpiForWindow(hwnd);
        if d == 0 { 96 } else { d }
    }
}

pub fn enumerate_monitors() -> Vec<MonitorMetrics> {
    let mut list: Vec<MonitorMetrics> = Vec::new();
    unsafe {
        let ptr = &mut list as *mut Vec<MonitorMetrics> as isize;
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(enum_mon_proc), LPARAM(ptr));
    }
    if list.is_empty() {
        list.push(MonitorMetrics {
            handle: HMONITOR::default(),
            rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            dpi: 96,
            is_primary: true,
        });
    }
    list
}

pub fn primary_monitor() -> MonitorMetrics {
    let mons = enumerate_monitors();
    mons.into_iter()
        .find(|m| m.is_primary)
        .unwrap_or_else(|| enumerate_monitors()[0])
}

pub fn monitor_at_cursor() -> MonitorMetrics {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
            if let Some(m) = metrics_from_hmonitor(hmon) {
                return m;
            }
        }
    }
    primary_monitor()
}

pub fn monitor_for_window(hwnd: HWND) -> MonitorMetrics {
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        if let Some(m) = metrics_from_hmonitor(hmon) {
            return m;
        }
    }
    primary_monitor()
}

fn metrics_from_hmonitor(hmon: HMONITOR) -> Option<MonitorMetrics> {
    unsafe {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut info).as_bool() {
            return None;
        }
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        Some(MonitorMetrics {
            handle: hmon,
            rect: info.rcMonitor,
            work_rect: info.rcWork,
            dpi: dpi_x.max(96),
            is_primary: (info.dwFlags & 1) != 0,
        })
    }
}

unsafe extern "system" fn enum_mon_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _lprect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorMetrics>);
    if let Some(m) = metrics_from_hmonitor(hmon) {
        list.push(m);
    }
    BOOL(1)
}
