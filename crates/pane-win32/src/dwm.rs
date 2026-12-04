use std::time::Instant;

use windows::Win32::Foundation::{BOOL, HWND, RECT, SIZE};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail,
    DwmSetWindowAttribute, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWMWA_EXCLUDED_FROM_PEEK, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_SYSTEMBACKDROP_TYPE,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWM_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWMSBT_MAINWINDOW, DWMSBT_TRANSIENTWINDOW,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsIconic, SetForegroundWindow, ShowWindow, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWMAXIMIZED, WINDOWPLACEMENT,
};

#[derive(Debug, Clone, Copy)]
pub enum BackdropMaterial {
    Mica,
    Acrylic,
}

/// Applies true Windows 11 Glassmorphism:
/// 1. Extends DWM glass frame into the entire client area (`MARGINS { -1, -1, -1, -1 }`)
/// 2. Enables native Windows 11 rounded corners (`DWMWCP_ROUND`)
/// 3. Applies Windows 11 System Backdrop (`DWMSBT_TRANSIENTWINDOW` Acrylic or `DWMSBT_MAINWINDOW` Mica)
/// 4. Sets immersive dark/light mode for proper tinting and shadow
pub fn apply_win11_window_style(hwnd: HWND, dark_mode: bool, material: BackdropMaterial) {
    unsafe {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let dark_val: i32 = if dark_mode { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        let backdrop: DWM_SYSTEMBACKDROP_TYPE = match material {
            BackdropMaterial::Mica => DWMSBT_MAINWINDOW,
            BackdropMaterial::Acrylic => DWMSBT_TRANSIENTWINDOW,
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const _,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
    }
}

/// Excludes the floating dock from Windows Aero Peek so it behaves like a native shell bar.
pub fn exclude_from_peek(hwnd: HWND) {
    unsafe {
        let val: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_EXCLUDED_FROM_PEEK,
            &val as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Safe RAII wrapper for a hardware-accelerated DWM live window thumbnail (`HTHUMBNAIL`).
pub struct DwmThumbnail {
    handle: isize,
}

impl DwmThumbnail {
    pub fn register(dest_hwnd: HWND, src_hwnd: HWND) -> Option<Self> {
        if dest_hwnd.0.is_null() || src_hwnd.0.is_null() {
            return None;
        }
        unsafe {
            let h = DwmRegisterThumbnail(dest_hwnd, src_hwnd).ok()?;
            if h == 0 {
                None
            } else {
                Some(Self { handle: h })
            }
        }
    }

    pub fn source_size(&self) -> Option<(i32, i32)> {
        unsafe {
            let sz: SIZE = DwmQueryThumbnailSourceSize(self.handle).ok()?;
            if sz.cx > 0 && sz.cy > 0 {
                Some((sz.cx, sz.cy))
            } else {
                None
            }
        }
    }

    pub fn update(&self, dst: RECT, opacity: u8, client_only: bool) {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_OPACITY
                | DWM_TNP_VISIBLE
                | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: dst,
            rcSource: RECT::default(),
            opacity,
            fVisible: BOOL(1),
            fSourceClientAreaOnly: BOOL(if client_only { 1 } else { 0 }),
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.handle, &props);
        }
    }
}

impl Drop for DwmThumbnail {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                let _ = DwmUnregisterThumbnail(self.handle);
            }
            self.handle = 0;
        }
    }
}

/// Returns the screen rect of a window, even if currently minimized (falls back to its restored/maximized rect).
pub fn target_window_rect(hwnd: HWND, monitor_rect: RECT) -> RECT {
    unsafe {
        if !IsIconic(hwnd).as_bool() {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_ok() && (r.right - r.left) > 40 && (r.bottom - r.top) > 40 {
                return r;
            }
        }
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut wp).is_ok() {
            if wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 {
                return monitor_rect;
            }
            let r = wp.rcNormalPosition;
            if (r.right - r.left) > 40 && (r.bottom - r.top) > 40 {
                return r;
            }
        }
        // Fallback: centered 70% of monitor
        let mw = monitor_rect.right - monitor_rect.left;
        let mh = monitor_rect.bottom - monitor_rect.top;
        RECT {
            left: monitor_rect.left + mw / 6,
            top: monitor_rect.top + mh / 6,
            right: monitor_rect.right - mw / 6,
            bottom: monitor_rect.bottom - mh / 6,
        }
    }
}

/// Temporarily suppresses Windows' duplicate DWM restore/minimize animation on `hwnd`
/// so Pane's single smooth zoom animation never double-pops.
unsafe fn set_dwm_transitions_disabled(hwnd: HWND, disabled: bool) {
    let val: i32 = if disabled { 1 } else { 0 };
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_TRANSITIONS_FORCEDISABLED,
        &val as *const _ as *const _,
        std::mem::size_of::<i32>() as u32,
    );
}

/// Hardware-accelerated 60fps DWM window open/restore & minimize zoom animation.
pub struct WindowTransition {
    pub thumb: DwmThumbnail,
    pub src_hwnd: HWND,
    pub from: RECT,
    pub to: RECT,
    pub is_opening: bool,
    pub started: Instant,
    pub duration_ms: f32,
    pub monitor_origin: (i32, i32),
    revealed_at: Option<Instant>,
}

impl WindowTransition {
    pub fn start_open(
        overlay_hwnd: HWND,
        src_hwnd: HWND,
        icon_screen_rect: RECT,
        monitor_rect: RECT,
    ) -> Option<Self> {
        let to = target_window_rect(src_hwnd, monitor_rect);
        let thumb = DwmThumbnail::register(overlay_hwnd, src_hwnd)?;
        let tr = Self {
            thumb,
            src_hwnd,
            from: icon_screen_rect,
            to,
            is_opening: true,
            started: Instant::now(),
            duration_ms: 195.0,
            monitor_origin: (monitor_rect.left, monitor_rect.top),
            revealed_at: None,
        };
        tr.apply_progress(0.0);
        Some(tr)
    }

    pub fn start_minimize(
        overlay_hwnd: HWND,
        src_hwnd: HWND,
        icon_screen_rect: RECT,
        monitor_rect: RECT,
    ) -> Option<Self> {
        let from = target_window_rect(src_hwnd, monitor_rect);
        let thumb = DwmThumbnail::register(overlay_hwnd, src_hwnd)?;
        let tr = Self {
            thumb,
            src_hwnd,
            from,
            to: icon_screen_rect,
            is_opening: false,
            started: Instant::now(),
            duration_ms: 185.0,
            monitor_origin: (monitor_rect.left, monitor_rect.top),
            revealed_at: None,
        };
        // Cover the window at t=0 first, then silently minimize without Windows' duplicate animation
        tr.apply_progress(0.0);
        unsafe {
            set_dwm_transitions_disabled(src_hwnd, true);
            let _ = ShowWindow(src_hwnd, SW_MINIMIZE);
            set_dwm_transitions_disabled(src_hwnd, false);
        }
        Some(tr)
    }

    /// Advances the DWM thumbnail rect & opacity. Returns `true` while still animating, `false` when finished.
    pub fn step(&mut self) -> bool {
        let elapsed = self.started.elapsed().as_secs_f32() * 1000.0;
        let t = (elapsed / self.duration_ms).clamp(0.0, 1.0);
        self.apply_progress(t);

        if t < 1.0 {
            return true;
        }

        if self.is_opening {
            // Silently restore & focus the real window UNDERNEATH our 100%-opaque thumbnail,
            // then hold 35ms (~2 DWM frames) before dropping the overlay so there is 0 blink and 0 double-pop!
            if let Some(at) = self.revealed_at {
                return at.elapsed().as_millis() < 35;
            }
            unsafe {
                set_dwm_transitions_disabled(self.src_hwnd, true);
                if IsIconic(self.src_hwnd).as_bool() {
                    let _ = ShowWindow(self.src_hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(self.src_hwnd);
                set_dwm_transitions_disabled(self.src_hwnd, false);
            }
            self.revealed_at = Some(Instant::now());
            return true;
        }

        false
    }

    fn apply_progress(&self, t: f32) {
        // Smooth cubic ease-out for opening, cubic ease-in-out for minimizing
        let e = if self.is_opening {
            1.0 - (1.0 - t).powi(3)
        } else if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
        };

        let lerp = |a: i32, b: i32| a + ((b - a) as f32 * e).round() as i32;
        let ox = self.monitor_origin.0;
        let oy = self.monitor_origin.1;
        let dst = RECT {
            left: lerp(self.from.left, self.to.left) - ox,
            top: lerp(self.from.top, self.to.top) - oy,
            right: lerp(self.from.right, self.to.right) - ox,
            bottom: lerp(self.from.bottom, self.to.bottom) - oy,
        };
        let opacity = if self.is_opening {
            (70.0 + 185.0 * e).clamp(0.0, 255.0) as u8
        } else {
            (255.0 * (1.0 - e)).clamp(0.0, 255.0) as u8
        };
        self.thumb.update(dst, opacity, false);
    }

    /// Completes the transition cleanly (window is already restored & composited underneath).
    pub fn finish(self) {
        if self.is_opening && self.revealed_at.is_none() {
            unsafe {
                set_dwm_transitions_disabled(self.src_hwnd, true);
                if IsIconic(self.src_hwnd).as_bool() {
                    let _ = ShowWindow(self.src_hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(self.src_hwnd);
                set_dwm_transitions_disabled(self.src_hwnd, false);
            }
        }
    }
}
