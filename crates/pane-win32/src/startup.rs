use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE,
    REG_SZ,
};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

use crate::to_wide_null;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TASK_NAME: &str = "PaneAutoStart";
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const VALUE_NAME: PCWSTR = w!("Pane");

/// Registers or removes `Pane` auto-start using BOTH:
/// 1. A battery-safe Windows Task Scheduler `ONLOGON` task (`PaneAutoStart`, 3s logon delay)
///    — immune to Windows 11 Explorer startup throttling & works on laptop battery.
/// 2. `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Pane` (with `StartupApproved` enabled)
///    so it also appears cleanly in Task Manager → Startup apps.
pub fn set_launch_at_startup(enabled: bool) -> bool {
    // Clean up any legacy Startup folder .lnk to avoid double-launch races
    if let Some(lnk) = startup_shortcut_path() {
        let _ = std::fs::remove_file(lnk);
    }
    let task_ok = set_scheduled_task(enabled);
    let reg_ok = set_registry_run(enabled);
    task_ok || reg_ok
}

fn set_scheduled_task(enabled: bool) -> bool {
    if !enabled {
        return Command::new("schtasks.exe")
            .args(["/Delete", "/TN", TASK_NAME, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    }

    let Some(exe) = current_exe_path() else {
        return false;
    };
    let exe_str = escape_xml(&exe.to_string_lossy());
    let work_dir = exe
        .parent()
        .map(|p| escape_xml(&p.to_string_lossy()))
        .unwrap_or_default();

    let user_id = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(dom), Ok(usr)) if !dom.is_empty() && !usr.is_empty() => format!("{dom}\\{usr}"),
        (_, Ok(usr)) => usr,
        _ => String::new(),
    };
    let user_id_xml = escape_xml(&user_id);

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Automatically launches Pane Smart Dock &amp; Desktop Widgets at Windows logon.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user_id_xml}</UserId>
      <Delay>PT3S</Delay>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user_id_xml}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe_str}</Command>
      <Arguments>--startup</Arguments>
      <WorkingDirectory>{work_dir}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>"#
    );

    // Write UTF-16LE with BOM to temp file for schtasks /XML
    let xml_path = std::env::temp_dir().join("pane_autostart_task.xml");
    let mut bytes: Vec<u8> = Vec::with_capacity(xml.len() * 2 + 2);
    bytes.extend_from_slice(&[0xFF, 0xFE]);
    for u in xml.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    if std::fs::write(&xml_path, &bytes).is_err() {
        return false;
    }

    let ok = Command::new("schtasks.exe")
        .args([
            "/Create",
            "/F",
            "/TN",
            TASK_NAME,
            "/XML",
            &xml_path.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&xml_path);
    ok
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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

/// Waits up to 15 seconds for Explorer's desktop shell (`Shell_TrayWnd`) and DWM to initialize
/// during early Windows logon before Pane creates DirectComposition / D3D11 surfaces.
pub fn wait_for_desktop_shell_ready() {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        let ready = unsafe {
            FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
                .map(|h| !h.0.is_null())
                .unwrap_or(false)
        };
        if ready {
            std::thread::sleep(Duration::from_millis(1000));
            return;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn is_launch_at_startup_enabled() -> bool {
    let task_exists = Command::new("schtasks.exe")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if task_exists {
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
