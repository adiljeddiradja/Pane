use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use pane_core::StartEntry;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    SHFileOperationW, ShellExecuteW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FO_DELETE,
    SHFILEOPSTRUCTW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::to_wide_null;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Indexes Start Menu shortcuts, pinned TaskBar apps, Desktop shortcuts, and built-in Windows tools.
pub fn index_start_menu() -> Vec<StartEntry> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("APPDATA") {
        let base = PathBuf::from(&p);
        roots.push(base.join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar"));
        roots.push(base.join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(p) = std::env::var_os("ProgramData") {
        roots.push(PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(p) = std::env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(p).join("Desktop"));
    }

    let mut out: Vec<StartEntry> = Vec::new();
    for root in &roots {
        scan_dir(root, 0, &mut out);
    }

    // Built-in Windows utilities so quick searches ("calc", "set", "term", "cmd", "task") always work
    for (name, path) in [
        ("Settings", "ms-settings:"),
        ("File Explorer", "explorer.exe"),
        ("Task Manager", "taskmgr.exe"),
        ("Windows Terminal", "wt.exe"),
        ("Command Prompt", "cmd.exe"),
        ("PowerShell", "powershell.exe"),
        ("Notepad", "notepad.exe"),
        ("Calculator", "calc.exe"),
        ("Paint", "mspaint.exe"),
        ("Snipping Tool", "ms-screenclip:"),
        ("Control Panel", "control.exe"),
    ] {
        out.push(StartEntry {
            name: name.to_string(),
            path: path.to_string(),
        });
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

fn scan_dir(dir: &Path, depth: u8, out: &mut Vec<StartEntry>) {
    if depth > 3 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path, depth + 1, out);
            continue;
        }
        let is_lnk = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false);
        if !is_lnk {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let low = stem.to_lowercase();
            if low.contains("uninstall") || low.contains("readme") || low.contains("documentation") {
                continue;
            }
            out.push(StartEntry {
                name: stem.to_string(),
                path: path.to_string_lossy().to_string(),
            });
        }
    }
}

/// Opens a `.lnk` / `.exe` / document through the shell.
pub fn launch_path(path: &str) {
    let wide = to_wide_null(path);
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

/// 0 = sleep, 1 = restart, 2 = shutdown
pub fn power_action(kind: u8) {
    let mut cmd = match kind {
        0 => {
            let mut c = Command::new("rundll32.exe");
            c.args(["powrprof.dll,SetSuspendState", "0,1,0"]);
            c
        }
        1 => {
            let mut c = Command::new("shutdown.exe");
            c.args(["/r", "/t", "0"]);
            c
        }
        _ => {
            let mut c = Command::new("shutdown.exe");
            c.args(["/s", "/t", "0"]);
            c
        }
    };
    let _ = cmd.creation_flags(CREATE_NO_WINDOW).spawn();
}

/// Locks the Windows desktop immediately (`LockWorkStation`).
pub fn lock_workstation() {
    let _ = Command::new("rundll32.exe")
        .args(["user32.dll,LockWorkStation"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// Reveals a file in Explorer (used by the Dynamic Island file shelf).
pub fn reveal_in_explorer(path: &str) {
    if path.contains('"') {
        return;
    }
    let _ = Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn();
}

/// Moves one or more files/folders to the Windows Recycle Bin silently.
pub fn move_to_recycle_bin(paths: &[String]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        wide.extend(p.encode_utf16());
        wide.push(0);
    }
    wide.push(0); // double-null terminator required by SHFileOperationW

    let mut op = SHFILEOPSTRUCTW {
        hwnd: HWND::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        pTo: PCWSTR::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT).0 as u16,
        fAnyOperationsAborted: false.into(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };
    unsafe { SHFileOperationW(&mut op) == 0 }
}
