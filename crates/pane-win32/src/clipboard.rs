use std::ptr::copy_nonoverlapping;

use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Shell::{DragQueryFileW, DROPFILES, HDROP};

pub const WM_CLIPBOARDUPDATE_MSG: u32 = 0x031D;
const CF_UNICODETEXT_ID: u32 = 13;
const CF_HDROP_ID: u32 = 15;

/// Registers `hwnd` to receive event-driven `WM_CLIPBOARDUPDATE` messages (0% polling CPU).
pub fn register_clipboard_listener(hwnd: HWND) -> bool {
    unsafe { AddClipboardFormatListener(hwnd).is_ok() }
}

pub fn unregister_clipboard_listener(hwnd: HWND) {
    unsafe {
        let _ = RemoveClipboardFormatListener(hwnd);
    }
}

/// Reads the latest text or dropped file path(s) from the Windows clipboard.
pub fn read_clipboard_entry() -> Option<String> {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let result = if IsClipboardFormatAvailable(CF_UNICODETEXT_ID).is_ok() {
            read_unicode_locked()
        } else if IsClipboardFormatAvailable(CF_HDROP_ID).is_ok() {
            read_hdrop_locked()
        } else {
            None
        };
        let _ = CloseClipboard();
        result.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

unsafe fn read_unicode_locked() -> Option<String> {
    let handle = GetClipboardData(CF_UNICODETEXT_ID).ok()?;
    let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while len < 4096 && *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    let text = String::from_utf16_lossy(slice);
    let _ = GlobalUnlock(HGLOBAL(handle.0));
    Some(text)
}

unsafe fn read_hdrop_locked() -> Option<String> {
    let handle = GetClipboardData(CF_HDROP_ID).ok()?;
    let hdrop = HDROP(handle.0);
    let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
    if count == 0 {
        return None;
    }
    let mut paths = Vec::new();
    for i in 0..count.min(4) {
        let len = DragQueryFileW(hdrop, i, None);
        if len > 0 {
            let mut buf = vec![0u16; len as usize + 1];
            let _ = DragQueryFileW(hdrop, i, Some(&mut buf));
            let s = String::from_utf16_lossy(&buf[..len as usize]);
            if !s.is_empty() {
                paths.push(s);
            }
        }
    }
    if paths.is_empty() {
        None
    } else {
        Some(paths.join("\n"))
    }
}

/// Writes UTF-16 text into the Windows clipboard cleanly.
pub fn write_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_UNICODETEXT_ID, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        ok
    }
}

/// Copies file path(s) as `CF_HDROP` into the Windows clipboard so the user can paste
/// them directly into Explorer, WhatsApp, Discord, or any browser upload dialog (`Ctrl+V`).
pub fn copy_files_to_clipboard(paths: &[String]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        wide.extend(p.encode_utf16());
        wide.push(0);
    }
    wide.push(0); // double-null terminator

    let header_sz = std::mem::size_of::<DROPFILES>();
    let total_bytes = header_sz + wide.len() * std::mem::size_of::<u16>();

    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total_bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        let df = DROPFILES {
            pFiles: header_sz as u32,
            pt: Default::default(),
            fNC: false.into(),
            fWide: true.into(),
        };
        copy_nonoverlapping(&df as *const DROPFILES as *const u8, ptr, header_sz);
        copy_nonoverlapping(
            wide.as_ptr() as *const u8,
            ptr.add(header_sz),
            wide.len() * std::mem::size_of::<u16>(),
        );
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_HDROP_ID, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        ok
    }
}
