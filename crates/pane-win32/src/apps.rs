use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use pane_core::{AppEntry, IconRgba, PinnedApp};
use windows::core::{w, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LWIN,
};
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow,
    GWL_EXSTYLE, GW_OWNER, SC_MINIMIZE, SC_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WM_SYSCOMMAND,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use crate::icon::extract_app_icon_bgra;
use crate::to_wide_null;

/// Persistent HICON->BGRA cache keyed by app key / exe path.
/// Caches both hits and misses so we never re-extract icons that were already queried.
pub fn cached_icon(key: &str, hwnd_raw: isize, exe_path: &str) -> Option<Arc<IconRgba>> {
    static ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<IconRgba>>>>> = OnceLock::new();
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let cache_key = if !exe_path.is_empty() && !key.starts_with("pwa::") {
        format!("exe::{}", exe_path.to_ascii_lowercase())
    } else {
        key.to_string()
    };
    if let Ok(guard) = cache.lock() {
        if let Some(existing) = guard.get(&cache_key) {
            return existing.clone();
        }
    }
    let extracted = extract_app_icon_bgra(hwnd_raw, exe_path);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 256 {
            // Evict only entries without icons first, never wipe the whole cache
            guard.retain(|_, v| v.is_some());
        }
        guard.insert(cache_key, extracted.clone());
    }
    extracted
}

pub fn collect_dock_apps(
    own_hwnd: HWND,
    custom_pinned: &[PinnedApp],
    unpinned_names: &[String],
) -> Vec<AppEntry> {
    let mut entries: Vec<AppEntry> = Vec::new();
    let mut index_by_key: HashMap<String, usize> = HashMap::new();

    // 1a. Read Windows TaskBar Pinned shortcuts (.lnk), skipping user-unpinned apps
    for (name, path) in enumerate_pinned_shortcuts() {
        let key = name.to_lowercase();
        if unpinned_names.iter().any(|u| u.eq_ignore_ascii_case(&key)) {
            continue;
        }
        if !index_by_key.contains_key(&key) {
            let path_str = path.to_string_lossy().to_string();
            let icon = cached_icon(&key, 0, &path_str);
            index_by_key.insert(key, entries.len());
            entries.push(AppEntry {
                name,
                exe_path: path_str,
                hwnd: 0,
                is_pinned: true,
                is_running: false,
                is_active: false,
                icon,
                badge: 0,
                windows: Vec::new(),
            });
        }
    }

    // 1b. Append user-pinned apps from Pane config
    for pinned in custom_pinned {
        let key = pinned.name.to_lowercase();
        if !index_by_key.contains_key(&key) {
            let icon = cached_icon(&key, 0, &pinned.exe_path);
            index_by_key.insert(key, entries.len());
            entries.push(AppEntry {
                name: pinned.name.clone(),
                exe_path: pinned.exe_path.clone(),
                hwnd: 0,
                is_pinned: true,
                is_running: false,
                is_active: false,
                icon,
                badge: 0,
                windows: Vec::new(),
            });
        }
    }

    // 2. Enumerate live top-level application windows
    let fg = unsafe { GetForegroundWindow() };
    let open_windows = enumerate_open_windows(own_hwnd);
    for (hwnd, title, exe_path) in open_windows {
        let exe_stem = Path::new(&exe_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&title)
            .to_string();
        let exe_lower = exe_stem.to_lowercase();
        let is_active = hwnd == fg;
        let hwnd_raw = hwnd.0 as isize;
        let badge = parse_title_badge(&title);
        let clean_title = strip_title_badge(&title);

        let (aumid, relaunch_name) = query_window_pwa_info(hwnd);
        let is_pwa = is_pwa_window(&exe_lower, &title, aumid.as_deref());
        let is_uwp_host = exe_lower == "applicationframehost";

        let display_name = if is_pwa {
            relaunch_name
                .filter(|s| !s.starts_with('@') && !s.is_empty())
                .unwrap_or_else(|| {
                    if clean_title.is_empty() {
                        exe_stem.clone()
                    } else {
                        clean_title.to_string()
                    }
                })
        } else if is_uwp_host {
            if clean_title.is_empty() {
                exe_stem.clone()
            } else {
                clean_title.to_string()
            }
        } else if exe_stem.is_empty() {
            title.clone()
        } else {
            exe_stem.clone()
        };

        // Determine unique key & try matching an existing pinned shortcut first
        let matched_idx = if is_pwa || is_uwp_host {
            let dn_low = display_name.to_lowercase();
            let pwa_key = if let Some(ref id) = aumid {
                format!("pwa::{}", id.to_lowercase())
            } else {
                format!("pwa::{dn_low}")
            };
            index_by_key.get(&pwa_key).copied().or_else(|| {
                // Match against a pinned .lnk whose name matches this PWA/UWP title
                entries.iter().position(|e| {
                    e.is_pinned && {
                        let en = e.name.to_lowercase();
                        en == dn_low || dn_low.starts_with(&en) || en.starts_with(&dn_low)
                    }
                })
            })
        } else {
            index_by_key.get(&exe_lower).copied()
        };

        let key = if is_pwa || is_uwp_host {
            if let Some(ref id) = aumid {
                format!("pwa::{}", id.to_lowercase())
            } else {
                format!("pwa::{}", display_name.to_lowercase())
            }
        } else {
            exe_lower
        };

        let win_label = if clean_title.is_empty() {
            display_name.clone()
        } else {
            clean_title.to_string()
        };
        if let Some(idx) = matched_idx {
            entries[idx].is_running = true;
            if entries[idx].hwnd == 0 || is_active {
                entries[idx].hwnd = hwnd_raw;
            }
            if !entries[idx].windows.iter().any(|(h, _)| *h == hwnd_raw) {
                entries[idx].windows.push((hwnd_raw, win_label));
            }
            entries[idx].badge = entries[idx].badge.max(badge);
            if entries[idx].icon.is_none() || is_pwa {
                if let Some(live_icon) = cached_icon(&key, hwnd_raw, &exe_path) {
                    entries[idx].icon = Some(live_icon);
                }
            }
            if is_active {
                entries[idx].is_active = true;
            }
        } else {
            let icon = cached_icon(&key, hwnd_raw, &exe_path);
            index_by_key.insert(key, entries.len());
            entries.push(AppEntry {
                name: display_name,
                exe_path,
                hwnd: hwnd_raw,
                is_pinned: false,
                is_running: true,
                is_active,
                icon,
                badge,
                windows: vec![(hwnd_raw, win_label)],
            });
        }
    }

    // Cap to a reasonable dock count so icons never overflow extreme widths
    entries.truncate(14);
    entries
}

fn enumerate_pinned_shortcuts() -> Vec<(String, PathBuf)> {
    static PINNED_CACHE: OnceLock<Mutex<(Instant, Vec<(String, PathBuf)>)>> = OnceLock::new();
    let cache = PINNED_CACHE.get_or_init(|| {
        Mutex::new((Instant::now() - Duration::from_secs(60), Vec::new()))
    });
    if let Ok(guard) = cache.lock() {
        if guard.0.elapsed() < Duration::from_secs(30) {
            return guard.1.clone();
        }
    }
    let mut out = Vec::new();
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return out;
    };
    let dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Internet Explorer")
        .join("Quick Launch")
        .join("User Pinned")
        .join("TaskBar");

    if let Ok(read_dir) = std::fs::read_dir(&dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk"))
                == Some(true)
            {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    out.push((stem.to_string(), path));
                }
            }
        }
    }
    if let Ok(mut guard) = cache.lock() {
        guard.0 = Instant::now();
        guard.1 = out.clone();
    }
    out
}

struct EnumAppCtx {
    own: HWND,
    out: Vec<(HWND, String, String)>,
}

fn enumerate_open_windows(own_hwnd: HWND) -> Vec<(HWND, String, String)> {
    let mut ctx = EnumAppCtx {
        own: own_hwnd,
        out: Vec::new(),
    };
    unsafe {
        let ptr = &mut ctx as *mut EnumAppCtx as isize;
        let _ = EnumWindows(Some(enum_app_windows_proc), LPARAM(ptr));
    }
    ctx.out
}

unsafe extern "system" fn enum_app_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumAppCtx);
    if hwnd == ctx.own || !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
    if !owner.0.is_null() && (ex_style & WS_EX_APPWINDOW.0) == 0 {
        return BOOL(1);
    }

    // Filter cloaked UWP / virtual-desktop windows
    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as *mut _,
        std::mem::size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return BOOL(1);
    }

    let mut title_buf = [0u16; 256];
    let len = GetWindowTextW(hwnd, &mut title_buf);
    if len <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&title_buf[..len as usize]);
    let exe_path = query_process_exe_path(hwnd).unwrap_or_default();
    ctx.out.push((hwnd, title, exe_path));
    BOOL(1)
}

pub fn query_process_exe_path(hwnd: HWND) -> Option<String> {
    static PID_EXE_CACHE: OnceLock<Mutex<HashMap<u32, String>>> = OnceLock::new();
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let cache = PID_EXE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock() {
            if let Some(existing) = guard.get(&pid) {
                return Some(existing.clone());
            }
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).is_ok();
        let _ = CloseHandle(handle);
        if ok && size > 0 {
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            if let Ok(mut guard) = cache.lock() {
                if guard.len() > 256 {
                    guard.clear();
                }
                guard.insert(pid, path.clone());
            }
            Some(path)
        } else {
            None
        }
    }
}

/// Opens, restores, or minimizes an app using `WM_SYSCOMMAND` (`SC_MINIMIZE`/`SC_RESTORE`)
/// so Windows plays its native hardware-accelerated DWM open/minimize animation.
/// Returns `true` if opening/restoring, `false` if minimizing.
pub fn activate_or_launch_app(app: &AppEntry) -> bool {
    unsafe {
        if app.is_running && app.hwnd != 0 {
            let hwnd = HWND(app.hwnd as *mut core::ffi::c_void);
            if app.is_active && !IsIconic(hwnd).as_bool() {
                let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
                return false;
            } else {
                if IsIconic(hwnd).as_bool() {
                    let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
                }
                let _ = SetForegroundWindow(hwnd);
                return true;
            }
        } else if !app.exe_path.is_empty() {
            let wide_path = to_wide_null(&app.exe_path);
            ShellExecuteW(
                HWND::default(),
                w!("open"),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            return true;
        }
        false
    }
}

/// Gracefully closes a running app window via `WM_CLOSE` (triggers native DWM fade-out animation).
pub fn close_app_window(app: &AppEntry) {
    if app.is_running && app.hwnd != 0 {
        unsafe {
            let hwnd = HWND(app.hwnd as *mut core::ffi::c_void);
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn trigger_start_menu() {
    unsafe {
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn strip_title_badge(title: &str) -> &str {
    let t = title.trim_start();
    if let Some(rest) = t.strip_prefix('(') {
        if let Some(end) = rest.find(')') {
            if rest[..end].trim().parse::<u32>().is_ok() {
                return rest[end + 1..].trim();
            }
        }
    }
    t.trim()
}

const PKEY_AUMID_FMTID: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_AUMID_FMTID,
    pid: 5,
};
const PKEY_RELAUNCH_DISPLAY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_AUMID_FMTID,
    pid: 4,
};

fn query_window_pwa_info(hwnd: HWND) -> (Option<String>, Option<String>) {
    unsafe {
        let Ok(store): Result<IPropertyStore, _> = SHGetPropertyStoreForWindow(hwnd) else {
            return (None, None);
        };
        let aumid = store
            .GetValue(&PKEY_APP_USER_MODEL_ID)
            .ok()
            .map(|pv| pv.to_string())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let name = store
            .GetValue(&PKEY_RELAUNCH_DISPLAY_NAME)
            .ok()
            .map(|pv| pv.to_string())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        (aumid, name)
    }
}

fn is_pwa_window(exe_lower: &str, title: &str, aumid: Option<&str>) -> bool {
    if let Some(id) = aumid {
        let low = id.to_lowercase();
        if low.contains("_crx_") || low.contains("webapp") || low.contains("chrome.app.") {
            return true;
        }
    }
    if matches!(exe_lower, "chrome_proxy" | "msedge_proxy") {
        return true;
    }
    if matches!(
        exe_lower,
        "chrome" | "brave" | "msedge" | "vivaldi" | "opera"
    ) {
        let t = title.replace('\u{200b}', "");
        let is_regular_browser = t.ends_with(" - Brave")
            || t.ends_with(" - Google Chrome")
            || t.ends_with(" - Microsoft Edge")
            || t.ends_with(" - Vivaldi")
            || t.ends_with(" - Opera")
            || t == "Brave"
            || t == "Google Chrome"
            || t == "Microsoft Edge";
        return !is_regular_browser;
    }
    false
}

/// Unread/notification count from a leading `(N)` in the window title, the convention used by
/// Telegram, WhatsApp Web, Gmail, Discord and most web apps. Returns 0 when absent.
fn parse_title_badge(title: &str) -> u32 {
    let t = title.trim_start();
    let Some(rest) = t.strip_prefix('(') else {
        return 0;
    };
    let Some(end) = rest.find(')') else {
        return 0;
    };
    rest[..end].trim().parse::<u32>().unwrap_or(0).min(99)
}

/// Brings a specific top-level window HWND to the foreground (restoring if minimized).
pub fn focus_window_hwnd(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Gracefully closes a specific top-level window HWND via `WM_CLOSE`.
pub fn close_window_hwnd(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    unsafe {
        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}
