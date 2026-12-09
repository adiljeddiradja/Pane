use std::collections::HashSet;
use std::path::Path;

use pane_core::TrayAppEntry;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, SetForegroundWindow,
    ShowWindow, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
};

use crate::apps::cached_icon;
use crate::to_wide_null;

const IGNORED_EXES: &[&str] = &[
    "explorer",
    "pane",
    "applicationframehost",
    "shellexperiencehost",
    "startmenuexperiencehost",
    "searchhost",
    "textinputhost",
    "systemsettings",
    "lockapp",
    "runtimebroker",
    "dwm",
    "csrss",
    "ctfmon",
    "conhost",
    "svchost",
    "taskhostw",
    "sihost",
    "dllhost",
    "fontdrvhost",
    "widgetservice",
    "widgets",
];

struct EnumCtx {
    own_hwnd: HWND,
    seen_exe: HashSet<String>,
    items: Vec<TrayAppEntry>,
}

/// Enumerates active background & tray utility applications running on the user's desktop
/// (including hidden tray-resident windows like Discord, Steam, OneDrive, Telegram, etc.)
/// so users can access them from Pane's `^` System Tray Overflow popover.
pub fn collect_tray_apps(own_hwnd: HWND) -> Vec<TrayAppEntry> {
    let mut ctx = EnumCtx {
        own_hwnd,
        seen_exe: HashSet::new(),
        items: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_tray_cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    ctx.items.truncate(12);
    ctx.items
}

unsafe extern "system" fn enum_tray_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    if hwnd == ctx.own_hwnd || ctx.items.len() >= 24 {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return BOOL(1);
    }
    let Some(exe_path) = query_exe_path(pid) else {
        return BOOL(1);
    };
    let stem = Path::new(&exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let low = stem.to_lowercase();
    if low.is_empty() || IGNORED_EXES.contains(&low.as_str()) {
        return BOOL(1);
    }
    // Skip Windows system binaries in System32
    let path_low = exe_path.to_lowercase();
    if path_low.contains("\\windows\\system32\\") || path_low.contains("\\windows\\systemapps\\") {
        return BOOL(1);
    }
    if !ctx.seen_exe.insert(low.clone()) {
        return BOOL(1);
    }

    let mut title_buf = [0u16; 128];
    let tlen = GetWindowTextW(hwnd, &mut title_buf);
    let title = if tlen > 0 {
        String::from_utf16_lossy(&title_buf[..tlen as usize])
    } else {
        String::new()
    };
    let display = pretty_exe_name(&stem, &title);
    let icon = cached_icon(&low, hwnd.0 as isize, &exe_path);

    ctx.items.push(TrayAppEntry {
        name: display,
        exe_path,
        hwnd: hwnd.0 as isize,
        icon,
    });
    BOOL(1)
}

fn query_exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if ok && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

fn pretty_exe_name(stem: &str, title: &str) -> String {
    let s = stem.trim();
    if !title.is_empty() && title.len() <= 24 && !title.contains("Default IME") && !title.contains("MSCTFIME") {
        return title.to_string();
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => "App".to_string(),
    }
}

/// Restores/focuses a tray app window or launches its exe to bring its UI to front.
pub fn focus_tray_app(hwnd_raw: isize, exe_path: &str) {
    if hwnd_raw != 0 {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
    if !exe_path.is_empty() {
        let wide = to_wide_null(exe_path);
        unsafe {
            ShellExecuteW(
                HWND::default(),
                w!("open"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
}
