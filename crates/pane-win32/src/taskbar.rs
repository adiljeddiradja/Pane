use std::sync::atomic::{AtomicBool, Ordering};

use pane_core::TaskbarMode;
use windows::core::w;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOW,
};

static TASKBAR_MODIFIED: AtomicBool = AtomicBool::new(false);
static ORIGINAL_WAS_AUTOHIDE: AtomicBool = AtomicBool::new(false);

/// Hides the Windows 11 taskbar AND expands the monitor work area (`SPI_GETWORKAREA`) to 100%
/// of the screen by enabling `ABS_AUTOHIDE` before `SW_HIDE`, so maximized apps fill the entire
/// screen edge-to-edge without leaving a 48px gap at the bottom.
/// Restores both visibility and original auto-hide state on Drop, panic, or Tray "Restore".
pub struct TaskbarGuard {
    current_mode: TaskbarMode,
}

impl TaskbarGuard {
    pub fn new(initial_mode: TaskbarMode) -> Self {
        let was_auto = query_taskbar_autohide();
        ORIGINAL_WAS_AUTOHIDE.store(was_auto, Ordering::SeqCst);
        let mut g = Self {
            current_mode: TaskbarMode::KeepNative,
        };
        g.apply_mode(initial_mode);
        g
    }

    pub fn apply_mode(&mut self, mode: TaskbarMode) {
        self.current_mode = mode;
        match mode {
            TaskbarMode::HideCompletely | TaskbarMode::AutoHide => {
                // 1. Expand Windows work area to full screen height via ABS_AUTOHIDE
                set_taskbar_autohide(true);
                // 2. Hide taskbar windows so the native taskbar never pops up over Pane
                set_taskbar_visibility(false);
                TASKBAR_MODIFIED.store(true, Ordering::SeqCst);
            }
            TaskbarMode::KeepNative => {
                restore_taskbar_global();
            }
        }
    }

    pub fn reapply_after_explorer_restart(&self) {
        if matches!(
            self.current_mode,
            TaskbarMode::HideCompletely | TaskbarMode::AutoHide
        ) {
            set_taskbar_autohide(true);
            set_taskbar_visibility(false);
        }
    }

    /// Suppresses Windows 11 Explorer from re-showing the auto-hidden taskbar when the cursor
    /// touches the bottom edge, while preserving the 100% full-screen work area.
    pub fn enforce_hidden(&self) {
        if !matches!(
            self.current_mode,
            TaskbarMode::HideCompletely | TaskbarMode::AutoHide
        ) {
            return;
        }
        unsafe {
            if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
                if !primary.0.is_null() && IsWindowVisible(primary).as_bool() {
                    let _ = ShowWindow(primary, SW_HIDE);
                }
            }
            let _ = EnumWindows(Some(hide_visible_secondary_taskbars), LPARAM(0));
        }
    }
}

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        restore_taskbar_global();
    }
}

/// Safe to call from Drop, panic hook, WM_ENDSESSION, or Tray menu.
pub fn restore_taskbar_global() {
    set_taskbar_visibility(true);
    if TASKBAR_MODIFIED.swap(false, Ordering::SeqCst) {
        let orig = ORIGINAL_WAS_AUTOHIDE.load(Ordering::SeqCst);
        set_taskbar_autohide(orig);
    }
}

fn query_taskbar_autohide() -> bool {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd);
        (state & (ABS_AUTOHIDE as usize)) != 0
    }
}

fn set_taskbar_autohide(enable: bool) {
    unsafe {
        let hwnd = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        if hwnd.0.is_null() {
            return;
        }
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            lParam: LPARAM(if enable { ABS_AUTOHIDE as isize } else { 0 }),
            ..Default::default()
        };
        SHAppBarMessage(ABM_SETSTATE, &mut abd);
    }
}

fn set_taskbar_visibility(visible: bool) {
    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if !primary.0.is_null() {
                let _ = ShowWindow(primary, cmd);
            }
        }
        let _ = EnumWindows(
            Some(enum_secondary_taskbars),
            LPARAM(if visible { 1 } else { 0 }),
        );
    }
}

unsafe extern "system" fn hide_visible_secondary_taskbars(hwnd: HWND, _lparam: LPARAM) -> BOOL {
    if IsWindowVisible(hwnd).as_bool() {
        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class_buf);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
            if class_name == "Shell_SecondaryTrayWnd" {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    BOOL(1)
}

unsafe extern "system" fn enum_secondary_taskbars(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut class_buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut class_buf);
    if len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
        if class_name == "Shell_SecondaryTrayWnd" {
            let cmd = if lparam.0 != 0 { SW_SHOW } else { SW_HIDE };
            let _ = ShowWindow(hwnd, cmd);
        }
    }
    BOOL(1)
}
