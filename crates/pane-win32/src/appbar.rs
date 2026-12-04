use pane_core::DockEdge;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};

pub struct AppBarReservation {
    hwnd: HWND,
    registered: bool,
}

impl AppBarReservation {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            registered: false,
        }
    }

    pub fn update(&mut self, reserve: bool, edge: DockEdge, monitor_rect: RECT, height_px: i32) {
        if !reserve {
            self.remove();
            return;
        }
        unsafe {
            if !self.registered {
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: self.hwnd,
                    uCallbackMessage: windows::Win32::UI::WindowsAndMessaging::WM_APP + 50,
                    ..Default::default()
                };
                if SHAppBarMessage(ABM_NEW, &mut abd) != 0 {
                    self.registered = true;
                }
            }
            if !self.registered {
                return;
            }

            let u_edge = match edge {
                DockEdge::Top => ABE_TOP,
                DockEdge::Bottom => ABE_BOTTOM,
            };
            let rc = match edge {
                DockEdge::Top => RECT {
                    left: monitor_rect.left,
                    top: monitor_rect.top,
                    right: monitor_rect.right,
                    bottom: monitor_rect.top + height_px,
                },
                DockEdge::Bottom => RECT {
                    left: monitor_rect.left,
                    top: monitor_rect.bottom - height_px,
                    right: monitor_rect.right,
                    bottom: monitor_rect.bottom,
                },
            };

            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: self.hwnd,
                uEdge: u_edge,
                rc,
                ..Default::default()
            };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            match edge {
                DockEdge::Top => abd.rc.bottom = abd.rc.top + height_px,
                DockEdge::Bottom => abd.rc.top = abd.rc.bottom - height_px,
            }
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
    }

    pub fn remove(&mut self) {
        if !self.registered {
            return;
        }
        unsafe {
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: self.hwnd,
                ..Default::default()
            };
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
        self.registered = false;
    }
}

impl Drop for AppBarReservation {
    fn drop(&mut self) {
        self.remove();
    }
}
