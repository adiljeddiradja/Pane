use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, SetForegroundWindow,
    TrackPopupMenu, IDI_APPLICATION, MF_CHECKED, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP,
};

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 10;

pub const CMD_WIDGETS: u32 = 1001;
pub const CMD_SETTINGS: u32 = 1002;
pub const CMD_TOGGLE_EDGE: u32 = 1003;
pub const CMD_THEME_LIQUID: u32 = 1010;
pub const CMD_THEME_IOS: u32 = 1011;
pub const CMD_THEME_BLACK: u32 = 1012;
pub const CMD_THEME_WHITE: u32 = 1013;
pub const CMD_THEME_MIDNIGHT: u32 = 1014;
pub const CMD_SIZE_SMALL: u32 = 1020;
pub const CMD_SIZE_MEDIUM: u32 = 1021;
pub const CMD_SIZE_LARGE: u32 = 1022;
pub const CMD_TOGGLE_HIDE: u32 = 1030;
pub const CMD_TOGGLE_AUTOHIDE: u32 = 1040;
pub const CMD_TOGGLE_ISLAND: u32 = 1041;
pub const CMD_TOGGLE_ZEN: u32 = 1042;
pub const CMD_TOGGLE_STARTUP: u32 = 1043;
pub const CMD_TOGGLE_PET: u32 = 1044;
pub const CMD_PET_SLEEP: u32 = 1045;
pub const CMD_RESTORE_TASKBAR: u32 = 1031;
pub const CMD_QUIT: u32 = 1099;

// Per-desktop-widget right-click context menu commands
pub const DW_CMD_LOCK: u32 = 2001;
pub const DW_CMD_SNAP: u32 = 2002;
pub const DW_CMD_SCALE_SM: u32 = 2010;
pub const DW_CMD_SCALE_MD: u32 = 2011;
pub const DW_CMD_SCALE_LG: u32 = 2012;
pub const DW_CMD_STYLE_DARK: u32 = 2020;
pub const DW_CMD_STYLE_LIGHT: u32 = 2021;
pub const DW_CMD_STYLE_TYPO: u32 = 2022;
pub const DW_CMD_CLK_STACKED: u32 = 2030;
pub const DW_CMD_CLK_SPLIT: u32 = 2031;
pub const DW_CMD_CLK_ANALOG: u32 = 2032;
pub const DW_CMD_HIDE: u32 = 2040;
pub const DW_CMD_SETTINGS: u32 = 2041;

// Pani desktop companion menus
pub const PET_CMD_HAB_DOCK: u32 = 4001;
pub const PET_CMD_HAB_ISLAND: u32 = 4002;
pub const PET_CMD_HAB_FREE: u32 = 4003;
pub const PET_CMD_SIZE_MINI: u32 = 4010;
pub const PET_CMD_SIZE_NORMAL: u32 = 4011;
pub const PET_CMD_SIZE_LARGE: u32 = 4012;
pub const PET_CMD_SLEEP: u32 = 4020;
pub const PET_CMD_ANCHOR: u32 = 4021;
pub const PET_CMD_AUTOWALK: u32 = 4022;
pub const PET_CMD_MUTE: u32 = 4023;
pub const PET_CMD_HIDE: u32 = 4030;
pub const PET_DROP_SHELF: u32 = 4101;
pub const PET_DROP_TRASH: u32 = 4102;
pub const APP_CMD_OPEN: u32 = 3001;
pub const APP_CMD_PIN_TOGGLE: u32 = 3002;
pub const APP_CMD_CLOSE: u32 = 3003;

pub struct TrayIcon {
    hwnd: HWND,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let mut s = Self { hwnd, added: false };
        s.add();
        s
    }

    pub fn add(&mut self) {
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_CALLBACK,
                hIcon: GetModuleHandleW(None)
                    .ok()
                    .and_then(|h| LoadIconW(h, PCWSTR(1 as *const u16)).ok())
                    .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
                    .unwrap_or_default(),
                ..Default::default()
            };
            let tip = "Pane — Native Windows 11 Smart Dock";
            for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
                *dst = src;
            }
            if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                self.added = true;
            }
        }
    }

    pub fn show_context_menu(hwnd: HWND) -> u32 {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return 0;
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_WIDGETS as usize, w!("Customize Dock & Widgets..."));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_EDGE as usize, w!("Move Dock Top / Bottom"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_THEME_LIQUID as usize, w!("Theme: Liquid Glass"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_THEME_IOS as usize, w!("Theme: iOS Glass"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_THEME_BLACK as usize, w!("Theme: Black"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_THEME_WHITE as usize, w!("Theme: White"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_THEME_MIDNIGHT as usize, w!("Theme: Midnight"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_SIZE_SMALL as usize, w!("Size: Small"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_SIZE_MEDIUM as usize, w!("Size: Medium"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_SIZE_LARGE as usize, w!("Size: Large"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_HIDE as usize, w!("Show / Hide Dock"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_AUTOHIDE as usize, w!("Toggle Smart Auto-Hide"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_ISLAND as usize, w!("Toggle Dynamic Island"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_ZEN as usize, w!("Desktop Widgets: Zen Mode"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_STARTUP as usize, w!("Start Pane with Windows (Auto-Start)"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_PET as usize, w!("Pani: Show / Hide Desktop Companion"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_PET_SLEEP as usize, w!("Pani: Sleep / Quiet Mode"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_RESTORE_TASKBAR as usize, w!("Restore Windows Taskbar"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, w!("Quit Pane"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0 as u32
        }
    }
    pub fn show_desktop_widget_menu(hwnd: HWND, locked: bool, is_clock: bool) -> u32 {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return 0;
            };
            let lock_lbl = if locked { w!("Unlock Position") } else { w!("Lock Position") };
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_LOCK as usize, lock_lbl);
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_SNAP as usize, w!("Toggle Snap-to-Grid (16px)"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_SCALE_SM as usize, w!("Scale: Small"));
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_SCALE_MD as usize, w!("Scale: Medium"));
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_SCALE_LG as usize, w!("Scale: Large"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_STYLE_DARK as usize, w!("Style: Frosted Dark"));
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_STYLE_LIGHT as usize, w!("Style: Frosted Light"));
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_STYLE_TYPO as usize, w!("Style: Minimalist Typographic"));
            if is_clock {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(menu, MF_STRING, DW_CMD_CLK_STACKED as usize, w!("Clock: Stacked Bold"));
                let _ = AppendMenuW(menu, MF_STRING, DW_CMD_CLK_SPLIT as usize, w!("Clock: Split Modern"));
                let _ = AppendMenuW(menu, MF_STRING, DW_CMD_CLK_ANALOG as usize, w!("Clock: Analog Glass"));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_HIDE as usize, w!("Hide Widget"));
            let _ = AppendMenuW(menu, MF_STRING, DW_CMD_SETTINGS as usize, w!("Desktop Widgets Settings..."));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0 as u32
        }
    }

    pub fn show_pet_menu(
        hwnd: HWND,
        habitat_idx: u8,
        size_idx: u8,
        sleeping: bool,
        anchored: bool,
        auto_walk: bool,
        muted: bool,
    ) -> u32 {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return 0;
            };
            let chk = |on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(menu, chk(habitat_idx == 0), PET_CMD_HAB_DOCK as usize, w!("Habitat: Dock Perch"));
            let _ = AppendMenuW(menu, chk(habitat_idx == 1), PET_CMD_HAB_ISLAND as usize, w!("Habitat: Dynamic Island Perch"));
            let _ = AppendMenuW(menu, chk(habitat_idx == 2), PET_CMD_HAB_FREE as usize, w!("Habitat: Free Roam / Desktop"));
            let _ = AppendMenuW(menu, chk(auto_walk), PET_CMD_AUTOWALK as usize, w!("Free Roam: Auto-Walk / Roam Freely"));
            let _ = AppendMenuW(menu, chk(anchored), PET_CMD_ANCHOR as usize, w!("Free Roam: Sit on Active Window Title Bar"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, chk(size_idx == 0), PET_CMD_SIZE_MINI as usize, w!("Size: Mini 48px"));
            let _ = AppendMenuW(menu, chk(size_idx == 1), PET_CMD_SIZE_NORMAL as usize, w!("Size: Normal 64px"));
            let _ = AppendMenuW(menu, chk(size_idx == 2), PET_CMD_SIZE_LARGE as usize, w!("Size: Large 84px"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, chk(sleeping), PET_CMD_SLEEP as usize, w!("Sleep / Quiet Mode"));
            let _ = AppendMenuW(menu, chk(muted), PET_CMD_MUTE as usize, w!("Mute Pet Sound"));
            let _ = AppendMenuW(menu, MF_STRING, PET_CMD_HIDE as usize, w!("Hide Pani"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0 as u32
        }
    }

    pub fn show_pet_drop_menu(hwnd: HWND, file_count: usize) -> u32 {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return 0;
            };
            let (shelf, trash) = if file_count > 1 {
                (w!("Add files to Quick Shelf"), w!("Move files to Recycle Bin"))
            } else {
                (w!("Add file to Quick Shelf"), w!("Move file to Recycle Bin"))
            };
            let _ = AppendMenuW(menu, MF_STRING, PET_DROP_SHELF as usize, shelf);
            let _ = AppendMenuW(menu, MF_STRING, PET_DROP_TRASH as usize, trash);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0 as u32
        }
    }

    pub fn show_app_context_menu(hwnd: HWND, is_pinned: bool, is_running: bool) -> u32 {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return 0;
            };
            let open_lbl = if is_running {
                w!("Open / Focus Window")
            } else {
                w!("Open Application")
            };
            let _ = AppendMenuW(menu, MF_STRING, APP_CMD_OPEN as usize, open_lbl);
            let pin_lbl = if is_pinned {
                w!("Unpin from Dock")
            } else {
                w!("Pin to Dock")
            };
            let _ = AppendMenuW(menu, MF_STRING, APP_CMD_PIN_TOGGLE as usize, pin_lbl);
            if is_running {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(menu, MF_STRING, APP_CMD_CLOSE as usize, w!("Close Window"));
            }

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0 as u32
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            unsafe {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
    }
}
