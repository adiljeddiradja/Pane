use std::sync::Arc;

use pane_core::IconRgba;
use windows::core::{w, GUID, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY,
};
use windows::Win32::UI::Shell::{
    ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    SHGFI_USEFILEATTRIBUTES,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, FindWindowExW, GetClassLongPtrW, GetIconInfo, LoadImageW, SendMessageTimeoutW,
    GCLP_HICON, GCLP_HICONSM, HICON, ICONINFO, ICON_BIG, ICON_SMALL, ICON_SMALL2, IMAGE_ICON,
    LR_LOADFROMFILE, SMTO_ABORTIFHUNG, WM_GETICON,
};

use crate::apps::query_process_exe_path;
use crate::to_wide_null;

const PKEY_APP_USER_MODEL_FMTID: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
const PKEY_RELAUNCH_ICON_RESOURCE: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_APP_USER_MODEL_FMTID,
    pid: 3,
};

/// Reads `PKEY_AppUserModel_RelaunchIconResource` from a window's property store.
/// Chromium/Brave/Edge PWAs store their crisp `.ico` path here.
unsafe fn query_relaunch_icon_resource(hwnd: HWND) -> Option<String> {
    let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
    let pv = store.GetValue(&PKEY_RELAUNCH_ICON_RESOURCE).ok()?;
    let s = pv.to_string();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Loads an HICON from a resource spec like `C:\...\App.ico` or `C:\...\App.ico,0` or `C:\...\app.exe,-101`.
unsafe fn load_icon_from_resource_spec(spec: &str) -> Option<IconRgba> {
    let cleaned = spec.trim().trim_matches('"');
    if cleaned.is_empty() {
        return None;
    }
    let (raw_path, icon_idx) = if let Some((p, idx_s)) = cleaned.rsplit_once(',') {
        if let Ok(idx) = idx_s.trim().parse::<i32>() {
            (p.trim().trim_matches('"'), idx)
        } else {
            (cleaned, 0)
        }
    } else {
        (cleaned, 0)
    };

    if raw_path.is_empty() || !std::path::Path::new(raw_path).exists() {
        return None;
    }

    let wide = to_wide_null(raw_path);
    if raw_path.to_ascii_lowercase().ends_with(".ico") {
        if let Ok(handle) = LoadImageW(
            None,
            PCWSTR(wide.as_ptr()),
            IMAGE_ICON,
            64,
            64,
            LR_LOADFROMFILE,
        ) {
            if !handle.0.is_null() {
                let hicon = HICON(handle.0);
                let img = hicon_to_premultiplied_bgra(hicon);
                let _ = DestroyIcon(hicon);
                if let Some(img) = img {
                    if !is_blank_or_white_square(&img) {
                        return Some(img);
                    }
                }
            }
        }
    }

    let mut large = HICON::default();
    let count = ExtractIconExW(PCWSTR(wide.as_ptr()), icon_idx, Some(&mut large), None, 1);
    if count > 0 && !large.0.is_null() {
        let img = hicon_to_premultiplied_bgra(large);
        let _ = DestroyIcon(large);
        if let Some(img) = img {
            if !is_blank_or_white_square(&img) {
                return Some(img);
            }
        }
    }
    None
}

/// Extracts a real native Windows application icon (`HICON`) from a running window (`WM_GETICON`,
/// `GetClassLongPtrW`), UWP child `Windows.UI.Core.CoreWindow`, or `.exe`/`.lnk` via `SHGetFileInfoW`
/// (with `SHGFI_USEFILEATTRIBUTES` fallback), filtering out blank/solid-white placeholder icons.
pub fn extract_app_icon_bgra(hwnd_raw: isize, exe_path: &str) -> Option<Arc<IconRgba>> {
    unsafe {
        // Resolve real UWP executable if hosted by ApplicationFrameHost.exe
        let mut resolved_path = exe_path.to_string();
        if hwnd_raw != 0 && exe_path.to_ascii_lowercase().contains("applicationframehost.exe") {
            let parent = HWND(hwnd_raw as *mut core::ffi::c_void);
            if let Ok(child) = FindWindowExW(
                parent,
                HWND::default(),
                w!("Windows.UI.Core.CoreWindow"),
                PCWSTR::null(),
            ) {
                if !child.0.is_null() {
                    if let Some(real_exe) = query_process_exe_path(child) {
                        resolved_path = real_exe;
                    }
                }
            }
        }

        // 0. Try PWA / modern app RelaunchIconResource (.ico) first for crisp 64x64 icons
        if hwnd_raw != 0 {
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            if let Some(spec) = query_relaunch_icon_resource(hwnd) {
                if let Some(img) = load_icon_from_resource_spec(&spec) {
                    return Some(Arc::new(img));
                }
            }
        }

        // 1. Try live window HICON via WM_GETICON & GetClassLongPtrW
        if hwnd_raw != 0 {
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            for icon_type in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
                let mut res: usize = 0;
                if SendMessageTimeoutW(
                    hwnd,
                    WM_GETICON,
                    WPARAM(icon_type as usize),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    40,
                    Some(&mut res),
                )
                .0 != 0
                    && res != 0
                {
                    let hicon = HICON(res as *mut core::ffi::c_void);
                    if let Some(img) = hicon_to_premultiplied_bgra(hicon) {
                        if !is_blank_or_white_square(&img) {
                            return Some(Arc::new(img));
                        }
                    }
                }
            }
            for idx in [GCLP_HICON, GCLP_HICONSM] {
                let cls_icon = GetClassLongPtrW(hwnd, idx);
                if cls_icon != 0 {
                    let hicon = HICON(cls_icon as *mut core::ffi::c_void);
                    if let Some(img) = hicon_to_premultiplied_bgra(hicon) {
                        if !is_blank_or_white_square(&img) {
                            return Some(Arc::new(img));
                        }
                    }
                }
            }
        }

        // 2. SHGetFileInfoW on resolved path (works for .exe, .lnk, and UWP real exe)
        if !resolved_path.is_empty() {
            let wide = to_wide_null(&resolved_path);
            for flags in [
                SHGFI_ICON | SHGFI_LARGEICON,
                SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
            ] {
                let mut shfi = SHFILEINFOW::default();
                let ret = SHGetFileInfoW(
                    PCWSTR(wide.as_ptr()),
                    FILE_ATTRIBUTE_NORMAL,
                    Some(&mut shfi),
                    std::mem::size_of::<SHFILEINFOW>() as u32,
                    flags,
                );
                if ret != 0 && !shfi.hIcon.0.is_null() {
                    let extracted = hicon_to_premultiplied_bgra(shfi.hIcon);
                    let _ = DestroyIcon(shfi.hIcon);
                    if let Some(img) = extracted {
                        if !is_blank_or_white_square(&img) {
                            return Some(Arc::new(img));
                        }
                    }
                }
            }
        }

        None
    }
}

/// Detects generic blank/solid-white placeholder squares returned by some UWP hosts.
fn is_blank_or_white_square(img: &IconRgba) -> bool {
    let mut visible = 0u32;
    let mut near_white = 0u32;
    for px in img.bgra_premul.chunks_exact(4) {
        let a = px[3];
        if a > 30 {
            visible += 1;
            // Compare premultiplied channels against alpha
            if px[0] >= a.saturating_sub(18)
                && px[1] >= a.saturating_sub(18)
                && px[2] >= a.saturating_sub(18)
            {
                near_white += 1;
            }
        }
    }
    if visible < 16 {
        return true;
    }
    (near_white as f32 / visible as f32) > 0.985
}

unsafe fn hicon_to_premultiplied_bgra(hicon: HICON) -> Option<IconRgba> {
    let mut info = ICONINFO::default();
    if GetIconInfo(hicon, &mut info).is_err() {
        return None;
    }

    let color_bmp = info.hbmColor;
    let mask_bmp = info.hbmMask;

    let result = if !color_bmp.0.is_null() {
        let mut bm = BITMAP::default();
        if GetObjectW(
            color_bmp,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        ) > 0
        {
            let w = bm.bmWidth.max(1) as u32;
            let h = bm.bmHeight.abs().max(1) as u32;
            let mut pixels = vec![0u8; (w * h * 4) as usize];

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let hdc = CreateCompatibleDC(None);
            let lines = GetDIBits(
                hdc,
                color_bmp,
                0,
                h,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            if lines > 0 {
                let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
                if !has_alpha && !mask_bmp.0.is_null() {
                    let mut mask_pixels = vec![0u8; (w * h * 4) as usize];
                    let _ = GetDIBits(
                        hdc,
                        mask_bmp,
                        0,
                        h,
                        Some(mask_pixels.as_mut_ptr() as *mut _),
                        &mut bmi,
                        DIB_RGB_COLORS,
                    );
                    for (px, m) in pixels.chunks_exact_mut(4).zip(mask_pixels.chunks_exact(4)) {
                        px[3] = if m[0] == 0 { 255 } else { 0 };
                    }
                }

                for px in pixels.chunks_exact_mut(4) {
                    let a = px[3] as u32;
                    if a < 255 {
                        px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                        px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                        px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
                    }
                }

                let _ = DeleteDC(hdc);
                Some(IconRgba {
                    width: w,
                    height: h,
                    bgra_premul: pixels,
                })
            } else {
                let _ = DeleteDC(hdc);
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    if !color_bmp.0.is_null() {
        let _ = DeleteObject(color_bmp);
    }
    if !mask_bmp.0.is_null() {
        let _ = DeleteObject(mask_bmp);
    }
    result
}
