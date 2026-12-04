use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::core::{w, Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE,
    REG_SZ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

use crate::to_wide_null;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const VALUE_NAME: PCWSTR = w!("Pane");

/// Registers or removes `Pane` in BOTH `HKCU\...\Run` (with `StartupApproved` enabled)
/// AND `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Pane.lnk` so Windows
/// reliably launches Pane after every reboot/sign-in.
pub fn set_launch_at_startup(enabled: bool) -> bool {
    let reg_ok = set_registry_run(enabled);
    let lnk_ok = set_startup_folder_shortcut(enabled);
    reg_ok || lnk_ok
}

fn set_registry_run(enabled: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            0,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }

        let ok = if enabled {
            if let Some(exe) = current_exe_path() {
                let cmd = format!("\"{}\" --startup", exe.to_string_lossy());
                let wide = to_wide_null(&cmd);
                let byte_len = wide.len() * std::mem::size_of::<u16>();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, byte_len);
                let set_ok = RegSetValueExW(hkey, VALUE_NAME, 0, REG_SZ, Some(bytes)).is_ok();
                ensure_startup_approved_enabled();
                set_ok
            } else {
                false
            }
        } else {
            let _ = RegDeleteValueW(hkey, VALUE_NAME);
            true
        };

        let _ = RegCloseKey(hkey);
        ok
    }
}

unsafe fn ensure_startup_approved_enabled() {
    let mut hkey = HKEY::default();
    if RegCreateKeyExW(
        HKEY_CURRENT_USER,
        APPROVED_KEY,
        0,
        None,
        REG_OPTION_NON_VOLATILE,
        KEY_SET_VALUE,
        None,
        &mut hkey,
        None,
    )
    .is_ok()
    {
        // 12-byte StartupApproved structure: byte 0 = 0x02 means Enabled
        let enabled_bytes: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let _ = RegSetValueExW(hkey, VALUE_NAME, 0, REG_BINARY, Some(&enabled_bytes));
        let _ = RegCloseKey(hkey);
    }
}

fn startup_shortcut_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
            .join("Pane.lnk"),
    )
}

fn set_startup_folder_shortcut(enabled: bool) -> bool {
    let Some(lnk_path) = startup_shortcut_path() else {
        return false;
    };
    if !enabled {
        let _ = std::fs::remove_file(&lnk_path);
        return true;
    }
    let Some(exe) = current_exe_path() else {
        return false;
    };
    if let Some(parent) = lnk_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(link): Result<IShellLinkW, _> =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            return false;
        };
        let exe_w = to_wide_null(&exe.to_string_lossy());
        let args_w = to_wide_null("--startup");
        let desc_w = to_wide_null("Pane — Native Windows 11 Smart Dock");
        let _ = link.SetPath(PCWSTR(exe_w.as_ptr()));
        let _ = link.SetArguments(PCWSTR(args_w.as_ptr()));
        let _ = link.SetDescription(PCWSTR(desc_w.as_ptr()));
        if let Some(dir) = exe.parent() {
            let dir_w = to_wide_null(&dir.to_string_lossy());
            let _ = link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()));
        }
        let Ok(persist): Result<IPersistFile, _> = link.cast() else {
            return false;
        };
        let lnk_w = to_wide_null(&lnk_path.to_string_lossy());
        persist.Save(PCWSTR(lnk_w.as_ptr()), true).is_ok()
    }
}

/// Waits up to 12 seconds for Explorer's desktop shell (`Shell_TrayWnd`) and DWM to initialize
/// during early Windows logon before Pane creates DirectComposition / D3D11 surfaces.
pub fn wait_for_desktop_shell_ready() {
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        let ready = unsafe {
            FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
                .map(|h| !h.0.is_null())
                .unwrap_or(false)
        };
        if ready {
            // Give DWM & GPU driver a short settle moment after Explorer appears
            std::thread::sleep(Duration::from_millis(800));
            return;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn is_launch_at_startup_enabled() -> bool {
    let lnk_exists = startup_shortcut_path().map(|p| p.exists()).unwrap_or(false);
    if lnk_exists {
        return true;
    }
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_QUERY_VALUE, &mut hkey).is_err() {
            return false;
        }
        let mut size: u32 = 0;
        let exists = RegQueryValueExW(hkey, VALUE_NAME, None, None, None, Some(&mut size)).is_ok()
            && size > 2;
        let _ = RegCloseKey(hkey);
        exists
    }
}

fn current_exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}
