use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsZoomed, GWL_STYLE,
    WS_CAPTION, WS_THICKFRAME,
};

/// Returns `true` ONLY for genuine fullscreen games or borderless fullscreen video players,
/// never for normal maximized desktop apps (Brave, Chrome, Explorer, VS Code, etc.).
pub fn is_fullscreen_active_on_monitor(monitor_rect: RECT, own_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == own_hwnd {
            return false;
        }

        // Exclude Desktop / Shell / Pane / Windows Snipping Tool overlay windows
        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(fg, &mut class_buf);
        if len > 0 {
            let cls = String::from_utf16_lossy(&class_buf[..len as usize]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "PaneDock"
                    | "PaneIsland"
                    | "PaneCustomizer"
                    | "PanePopover"
                    | "PanePreview"
                    | "PaneTransition"
                    | "PaneDesktopLayer"
                    | "ScreenClippingHost"
                    | "XamlExplorerHostIslandWindow"
                    | "Microsoft-Windows-SnipperToolbar"
            ) {
                return false;
            }
        }

        // A maximized desktop window (including frameless Electron/IDE apps) is NEVER a fullscreen game
        if IsZoomed(fg).as_bool() {
            return false;
        }

        // Measure visible extended frame bounds (excluding invisible DWM shadow borders)
        let mut rc = RECT::default();
        let got_ext = DwmGetWindowAttribute(
            fg,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rc as *mut _ as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok();
        if !got_ext && GetWindowRect(fg, &mut rc).is_err() {
            return false;
        }
        if !rect_covers_monitor(rc, monitor_rect) {
            return false;
        }

        // Exclusive Direct3D fullscreen game
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return true;
            }
        }

        // Normal maximized desktop windows have WS_CAPTION / WS_THICKFRAME; do NOT treat them as fullscreen.
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        let has_caption = (style & WS_CAPTION.0) == WS_CAPTION.0;
        let has_frame = (style & WS_THICKFRAME.0) != 0;
        if has_caption || has_frame {
            return false;
        }

        // Borderless fullscreen window covering the entire monitor
        true
    }
}

fn rect_covers_monitor(win: RECT, mon: RECT) -> bool {
    win.left <= mon.left
        && win.top <= mon.top
        && win.right >= mon.right
        && win.bottom >= mon.bottom
}
