use chrono::{Datelike, Local, NaiveDate};
use pane_core::{CalendarEvent, ColorRgba, DockState, PopoverKind, RectF, StartEntry, ThemeTokens};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use pane_win32::apps::cached_icon;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

const EVENT_COLORS: [u32; 5] = [0x0A84FF, 0x30D158, 0xFF9F0A, 0xBF5AF2, 0xFF453A];

const CAL_RIGHT_X: f32 = 320.0;
const CAL_ROW_H: f32 = 34.0;
const CAL_ROWS_Y: f32 = 50.0;
const CAL_MAX_ROWS: usize = 6;

pub fn popover_size(kind: &PopoverKind) -> (f32, f32) {
    match kind {
        PopoverKind::Weather => (280.0, 340.0),
        PopoverKind::Calendar { .. } => (520.0, 320.0),
        PopoverKind::Start => (400.0, 412.0),
        PopoverKind::Wifi | PopoverKind::Bluetooth => (310.0, 330.0),
        PopoverKind::AudioOutput => (310.0, 280.0),
        PopoverKind::ControlPanel => (344.0, 554.0),
        PopoverKind::TrayOverflow => (310.0, 310.0),
        PopoverKind::Clipboard => (340.0, 360.0),
        PopoverKind::QuickNote => (310.0, 168.0),
        _ => (380.0, 320.0),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopoverHit {
    None,
    Close,
    Refresh,
    ChangeCity,
    CalendarPrevMonth,
    CalendarNextMonth,
    CalendarToday,
    CalendarInputFocus,
    CalendarAddEvent,
    CalendarDeleteEvent(usize),
    StartLaunch(String),
    StartPower(u8), // 0 sleep, 1 restart, 2 shutdown
    WifiToggleRadio,
    WifiScan,
    WifiConnect(String),
    WifiDisconnect,
    WifiOpenAdvanced,
    BtToggleRadio,
    BtScan,
    BtToggleDevice { address: u64, connect: bool },
    BtOpenAdvanced,
    AudioSelectOutput(String),
    AudioOpenAdvanced,
    CpOpenWifi,
    CpOpenBluetooth,
    CpOpenAudio,
    CpToggleZen,
    CpToggleAutoHide,
    CpBrightness(u8),
    CpVolume(u8),
    CpToggleMute,
    CpMediaPrev,
    CpMediaPlayPause,
    CpMediaNext,
    CpOpenSettings,
    CpOpenCustomizer,
    CpLockPc,
    CpCycleTheme,
    CpTogglePomodoro,
    CpLaunchCalc,
    CpScreenshot,
    TrayFocusApp(usize),
    TrayRefresh,
    TrayOpenSettings,
    ClipboardCopy(usize),
    ClipboardClearAll,
    QuickNoteSave,
}

fn todays_events(state: &DockState) -> Vec<(usize, &CalendarEvent)> {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut v: Vec<(usize, &CalendarEvent)> = state
        .config
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.date == today)
        .collect();
    v.sort_by(|a, b| a.1.time.cmp(&b.1.time));
    v
}

fn score_start_match(name_lower: &str, query: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(1);
    }
    if name_lower == query {
        return Some(1000);
    }
    if name_lower.starts_with(query) {
        return Some(850 - (name_lower.len() as i32).min(100));
    }
    // Word-prefix match (e.g. "code" -> "Visual Studio Code", "edge" -> "Microsoft Edge")
    for word in name_lower.split(|c: char| !c.is_alphanumeric()) {
        if word.starts_with(query) {
            return Some(700 - (name_lower.len() as i32).min(100));
        }
    }
    // Acronym match (e.g. "vsc" -> "Visual Studio Code", "tm" -> "Task Manager")
    let acronym: String = name_lower
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| w.chars().next())
        .collect();
    if acronym.starts_with(query) {
        return Some(600);
    }
    if let Some(pos) = name_lower.find(query) {
        return Some(450 - (pos as i32).min(100));
    }
    // Ordered fuzzy subsequence match (e.g. "brv" -> "Brave", "ntpd" -> "Notepad")
    let mut qi = query.chars().peekable();
    let mut gaps = 0i32;
    let mut started = false;
    for ch in name_lower.chars() {
        if let Some(&qc) = qi.peek() {
            if ch == qc {
                qi.next();
                started = true;
            } else if started {
                gaps += 1;
            }
        }
    }
    if qi.peek().is_none() {
        return Some((260 - gaps * 4).max(50));
    }
    None
}

pub fn filtered_start_apps(state: &DockState) -> Vec<&StartEntry> {
    let q = state.start_query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return state.start_index.iter().take(12).collect();
    }
    let mut scored: Vec<(i32, &StartEntry)> = state
        .start_index
        .iter()
        .filter_map(|e| {
            let low = e.name.to_ascii_lowercase();
            score_start_match(&low, &q).map(|s| (s, e))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(12).map(|(_, e)| e).collect()
}

pub fn start_hover_index(state: &DockState, px: f32, py: f32) -> Option<usize> {
    let (w, _h) = popover_size(&PopoverKind::Start);
    let apps = filtered_start_apps(state);
    let cols = 3usize;
    let cw = (w - 32.0 - 16.0) / 3.0;
    let ch = 68.0;
    for i in 0..apps.len() {
        let x = 16.0 + (i % cols) as f32 * (cw + 8.0);
        let y = 58.0 + (i / cols) as f32 * (ch + 8.0);
        if RectF::new(x, y, cw, ch).contains(px, py) {
            return Some(i);
        }
    }
    None
}

pub fn render_popover(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    kind: &PopoverKind,
) {
    let tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    let (w, h) = popover_size(kind);
    let pop_t = state.animations.popover_in.value.clamp(0.0, 1.0);
    let scale = 0.92 + 0.08 * pop_t;
    let ty = (1.0 - pop_t) * 10.0;
    let tx = (w * (1.0 - scale)) * 0.5;

    unsafe {
        surface.d2d_ctx.BeginDraw();
        surface.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));

        surface.d2d_ctx.SetTransform(&Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: tx,
            M32: ty + (h * (1.0 - scale)),
        });

        let painter = WidgetPainter {
            ctx: &surface.d2d_ctx,
            dwrite: &gpu.dwrite_factory,
            tokens: &tokens,
        };

        // ControlPanel floats individual Liquid Glass pills & circles directly over desktop (no outer box, like macOS Tahoe)
        if !matches!(kind, PopoverKind::ControlPanel) {
            let is_conn = matches!(
                kind,
                PopoverKind::Wifi
                    | PopoverKind::Bluetooth
                    | PopoverKind::TrayOverflow
                    | PopoverKind::Clipboard
                    | PopoverKind::QuickNote
            );
            let bg = if is_conn {
                ColorRgba::new(13.0 / 255.0, 16.0 / 255.0, 24.0 / 255.0, 0.92 * pop_t)
            } else {
                ColorRgba::new(22.0 / 255.0, 24.0 / 255.0, 30.0 / 255.0, 0.78 * pop_t)
            };
            painter.fill_rounded_rect(RectF::new(0.0, 0.0, w, h), 18.0, bg);
            painter.stroke_rounded_rect(
                RectF::new(0.5, 0.5, w - 1.0, h - 1.0),
                18.0,
                ColorRgba::new(1.0, 1.0, 1.0, if is_conn { 0.22 } else { 0.18 } * pop_t),
                1.0,
            );

            let close_hov = is_conn && state.cp_hovered == Some(3);
            let close_prs = is_conn && state.cp_pressed == Some(3);
            let close_r = RectF::new(w - 36.0, 12.0, 24.0, 24.0);
            let cr = if close_prs { 11.0 } else { 12.0 };
            painter.fill_circle(
                close_r.x + 12.0,
                close_r.y + 12.0,
                cr,
                ColorRgba::new(1.0, 1.0, 1.0, if close_hov { 0.22 } else { 0.10 } * pop_t),
            );
            painter.draw_ios_close(
                close_r.x + 12.0,
                close_r.y + 12.0,
                4.0,
                ColorRgba::hex_rgb(0xFFFFFF, 0.92 * pop_t),
            );
        }

        match kind {
            PopoverKind::Weather => draw_weather_popover(&painter, state, w),
            PopoverKind::Calendar { year, month } => {
                draw_calendar_popover(&painter, state, *year, *month, w, h)
            }
            PopoverKind::Start => draw_start_popover(&painter, state, w, h),
            PopoverKind::Wifi => draw_wifi_popover(&painter, state, w, h),
            PopoverKind::Bluetooth => draw_bt_popover(&painter, state, w, h),
            PopoverKind::AudioOutput => draw_audio_popover(&painter, state, w, h),
            PopoverKind::SystemMonitor => draw_system_popover(&painter, state, w),
            PopoverKind::ScreenTime => draw_screentime_popover(&painter, state, w),
            PopoverKind::Media => draw_media_popover(&painter, state, w),
            PopoverKind::ControlPanel => draw_control_panel_popover(&painter, state, w, h),
            PopoverKind::TrayOverflow => draw_tray_overflow_popover(&painter, state, w, h),
            PopoverKind::Clipboard => draw_clipboard_popover(&painter, state, w, h),
            PopoverKind::QuickNote => draw_quick_note_popover(&painter, state, w, h),
        }

        surface.d2d_ctx.SetTransform(&Matrix3x2::identity());
        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

// ---------------------------------------------------------------------------- Start Menu Popover

fn draw_start_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);

    // Search input
    let sr = RectF::new(16.0, 14.0, w - 62.0, 32.0);
    p.fill_rounded_rect(sr, 10.0, ColorRgba::new(1.0, 1.0, 1.0, 0.10));
    p.stroke_rounded_rect(sr, 10.0, blue.with_alpha(0.70), 1.0);
    let shown = if state.start_query.is_empty() {
        "Type to search apps (fuzzy & acronym)\u{2026}".to_string()
    } else {
        format!("{}|", state.start_query)
    };
    p.draw_text_regular(
        &shown,
        RectF::new(sr.x + 12.0, sr.y, sr.w - 20.0, sr.h),
        12.0,
        -1,
        if state.start_query.is_empty() { muted } else { white },
    );

    // Apps grid (3 columns x 4 rows) with keyboard selection & mouse hover highlight
    let apps = filtered_start_apps(state);
    let cols = 3usize;
    let cw = (w - 32.0 - 16.0) / 3.0;
    let ch = 68.0;
    let sel_idx = if apps.is_empty() {
        0
    } else {
        state.start_selected.min(apps.len() - 1)
    };
    for (i, app) in apps.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x = 16.0 + col as f32 * (cw + 8.0);
        let y = 58.0 + row as f32 * (ch + 8.0);
        let r = RectF::new(x, y, cw, ch);
        let is_sel = i == sel_idx;
        let is_hov = state.start_hovered == Some(i);

        let bg = if is_sel {
            blue.with_alpha(0.28)
        } else if is_hov {
            ColorRgba::new(1.0, 1.0, 1.0, 0.14)
        } else {
            ColorRgba::new(1.0, 1.0, 1.0, 0.06)
        };
        p.fill_rounded_rect(r, 12.0, bg);
        if is_sel || is_hov {
            p.stroke_rounded_rect(
                RectF::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0),
                12.0,
                if is_sel {
                    blue.with_alpha(0.85)
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.22)
                },
                1.0,
            );
        }

        // Uniform squircle icon tile inside each Start grid card
        let tile = RectF::new(r.x + (r.w - 32.0) * 0.5, r.y + 7.0, 32.0, 32.0);
        p.fill_rounded_rect(tile, 8.5, ColorRgba::new(1.0, 1.0, 1.0, 0.09));
        if let Some(icon) = cached_icon(&app.name.to_lowercase(), 0, &app.path) {
            p.draw_bitmap_rgba(
                RectF::new(tile.x + 4.0, tile.y + 4.0, 24.0, 24.0),
                &icon,
                1.0,
            );
        } else {
            p.draw_ios_app_fallback_icon(tile, &app.name, &app.path);
        }
        p.draw_text_regular(
            &app.name,
            RectF::new(r.x + 6.0, r.y + 43.0, r.w - 12.0, 18.0),
            10.0,
            0,
            white,
        );
    }
    if apps.is_empty() {
        p.draw_text_regular(
            "No matching apps",
            RectF::new(16.0, 140.0, w - 32.0, 24.0),
            12.0,
            0,
            muted,
        );
    }

    // Subtle navigation hint above power bar
    p.draw_text_regular(
        "\u{2191}\u{2193}\u{2190}\u{2192} Navigate  \u{00B7}  Enter Open  \u{00B7}  Esc Close",
        RectF::new(16.0, h - 62.0, w - 32.0, 16.0),
        9.5,
        0,
        muted.with_alpha(0.65),
    );

    // Power strip: Sleep / Restart / Shutdown (2-click safety confirm)
    let py = h - 40.0;
    p.draw_line(16.0, py - 8.0, w - 16.0, py - 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.10), 1.0);
    let bw = (w - 32.0 - 16.0) / 3.0;
    let armed = state.power_armed.map(|(k, _)| k);
    for (idx, (lbl, col)) in [
        ("Sleep", ColorRgba::hex_rgb(0x0A84FF, 1.0)),
        ("Restart", ColorRgba::hex_rgb(0xFF9F0A, 1.0)),
        ("Shutdown", ColorRgba::hex_rgb(0xFF453A, 1.0)),
    ]
    .iter()
    .enumerate()
    {
        let r = RectF::new(16.0 + idx as f32 * (bw + 8.0), py, bw, 28.0);
        let is_armed = armed == Some(idx as u8);
        p.fill_rounded_rect(
            r,
            9.0,
            if is_armed {
                *col
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.08)
            },
        );
        p.draw_ios_power(r.x + 18.0, r.y + r.h * 0.5, 5.2, idx as u8, if is_armed { white } else { *col });
        let text = if is_armed { "Confirm?" } else { *lbl };
        p.draw_text(text, RectF::new(r.x + 28.0, r.y, r.w - 32.0, r.h), 10.8, true, -1, white);
    }
}

// ---------------------------------------------------------------------------- Wi-Fi Popover

fn squish_rect(r: RectF, pressed: bool) -> RectF {
    if !pressed {
        return r;
    }
    let dx = r.w * 0.035;
    let dy = r.h * 0.05;
    RectF::new(r.x + dx, r.y + dy, r.w - dx * 2.0, r.h - dy * 2.0)
}

fn draw_scan_shimmer(p: &WidgetPainter<'_>, w: f32, phase: f32) {
    let track = RectF::new(16.0, 42.0, w - 32.0, 2.5);
    p.fill_rounded_rect(track, 1.25, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
    let bar_w = track.w * 0.34;
    let t = (phase * 0.65).sin() * 0.5 + 0.5;
    let bx = track.x + (track.w - bar_w) * t;
    p.fill_rounded_rect(
        RectF::new(bx, track.y, bar_w, track.h),
        1.25,
        ColorRgba::hex_rgb(0x38D6FF, 0.92),
    );
}

/// Hover/press control ID for Wi-Fi & Bluetooth popovers (used for smooth 60fps tactile feedback).
pub fn list_control_at(kind: &PopoverKind, state: &DockState, px: f32, py: f32) -> Option<u8> {
    let (w, h) = popover_size(kind);
    if RectF::new(w - 36.0, 12.0, 24.0, 24.0).contains(px, py) {
        return Some(3);
    }
    if RectF::new(w - 126.0, h - 32.0, 112.0, 22.0).contains(px, py) {
        return Some(4);
    }
    match kind {
        PopoverKind::Wifi => {
            if RectF::new(92.0, 13.0, 52.0, 22.0).contains(px, py) {
                return Some(1);
            }
            if RectF::new(w - 110.0, 13.0, 68.0, 22.0).contains(px, py) {
                return Some(2);
            }
            let mut y = 50.0;
            for i in 0..state.wifi_networks.len().min(6) {
                let row = RectF::new(14.0, y, w - 28.0, 36.0);
                if row.contains(px, py) {
                    return Some(10 + i as u8);
                }
                y += 40.0;
            }
            None
        }
        PopoverKind::Bluetooth => {
            if RectF::new(108.0, 13.0, 52.0, 22.0).contains(px, py) {
                return Some(1);
            }
            if RectF::new(w - 110.0, 13.0, 68.0, 22.0).contains(px, py) {
                return Some(2);
            }
            let mut y = 50.0;
            for i in 0..state.bt_devices.len().min(6) {
                let row = RectF::new(14.0, y, w - 28.0, 36.0);
                if row.contains(px, py) {
                    return Some(10 + i as u8);
                }
                y += 40.0;
            }
            None
        }
        _ => None,
    }
}

fn draw_wifi_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);
    let cyan = ColorRgba::hex_rgb(0x38D6FF, 1.0);
    let phase = state.animations.eq_phase;

    p.draw_text("Wi-Fi", RectF::new(16.0, 12.0, 80.0, 24.0), 15.0, true, -1, white);

    let tog = squish_rect(RectF::new(92.0, 13.0, 52.0, 22.0), state.cp_pressed == Some(1));
    let tog_hov = state.cp_hovered == Some(1);
    p.fill_rounded_rect(
        tog,
        11.0,
        if state.system.wifi_enabled {
            if tog_hov { ColorRgba::hex_rgb(0x2897FF, 1.0) } else { blue }
        } else if tog_hov {
            ColorRgba::new(1.0, 1.0, 1.0, 0.24)
        } else {
            ColorRgba::new(1.0, 1.0, 1.0, 0.14)
        },
    );
    p.draw_text(
        if state.system.wifi_enabled { "ON" } else { "OFF" },
        tog,
        10.0,
        true,
        0,
        white,
    );

    let ref_r = squish_rect(RectF::new(w - 110.0, 13.0, 68.0, 22.0), state.cp_pressed == Some(2));
    let ref_hov = state.cp_hovered == Some(2);
    let scan_pulse = 0.5 + 0.5 * (phase * 1.4).sin();
    p.fill_rounded_rect(
        ref_r,
        11.0,
        if state.wifi_scanning {
            cyan.with_alpha(0.24 + 0.14 * scan_pulse)
        } else if ref_hov {
            ColorRgba::new(1.0, 1.0, 1.0, 0.22)
        } else {
            ColorRgba::new(1.0, 1.0, 1.0, 0.12)
        },
    );
    if state.wifi_scanning || ref_hov {
        p.stroke_rounded_rect(
            ref_r,
            11.0,
            if state.wifi_scanning { cyan.with_alpha(0.75) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.30) },
            1.0,
        );
    }
    let scan_fg = if state.wifi_scanning { ColorRgba::hex_rgb(0x96F4FF, 1.0) } else { white };
    p.draw_ios_refresh(
        ref_r.x + 13.0,
        ref_r.y + ref_r.h * 0.5,
        4.4,
        scan_fg,
        if state.wifi_scanning { phase * 2.4 } else { -0.4 },
    );
    p.draw_text(
        if state.wifi_scanning { "Scan…" } else { "Scan" },
        RectF::new(ref_r.x + 20.0, ref_r.y, ref_r.w - 22.0, ref_r.h),
        9.5,
        true,
        0,
        scan_fg,
    );

    if state.wifi_scanning || state.wifi_busy_ssid.is_some() {
        draw_scan_shimmer(p, w, phase);
    }

    let mut y = 50.0;
    for (idx, net) in state.wifi_networks.iter().take(6).enumerate() {
        let id = 10 + idx as u8;
        let hov = state.cp_hovered == Some(id);
        let prs = state.cp_pressed == Some(id);
        let busy = state.wifi_busy_ssid.as_deref() == Some(net.ssid.as_str());
        let row = RectF::new(14.0, y, w - 28.0, 36.0);
        p.fill_rounded_rect(
            row,
            10.0,
            if net.connected {
                blue.with_alpha(if hov { 0.32 } else { 0.24 })
            } else if hov {
                ColorRgba::new(1.0, 1.0, 1.0, 0.13)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.06)
            },
        );
        if hov || net.connected {
            p.stroke_rounded_rect(
                row,
                10.0,
                if net.connected { blue.with_alpha(0.45) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.18) },
                1.0,
            );
        }
        p.draw_wifi_icon(row.x + 18.0, row.y + 18.0, if net.connected { blue } else { white });
        p.draw_text(&net.ssid, RectF::new(row.x + 36.0, row.y + 3.0, row.w - 118.0, 17.0), 11.5, true, -1, white);
        let sub = format!(
            "{}%{}",
            net.signal,
            if busy {
                " · Updating…"
            } else if net.connected {
                " · Connected"
            } else if net.saved {
                " · Saved"
            } else if net.secure {
                " · Secured"
            } else {
                " · Open"
            }
        );
        p.draw_text_regular(
            &sub,
            RectF::new(row.x + 36.0, row.y + 19.0, row.w - 118.0, 14.0),
            9.5,
            -1,
            if net.connected { ColorRgba::hex_rgb(0x68C7FF, 0.95) } else { muted },
        );

        let btn = squish_rect(RectF::new(row.right() - 74.0, row.y + 6.0, 68.0, 24.0), prs);
        p.fill_rounded_rect(
            btn,
            8.0,
            if busy {
                cyan.with_alpha(0.32 + 0.15 * scan_pulse)
            } else if net.connected {
                ColorRgba::new(1.0, 1.0, 1.0, if hov { 0.26 } else { 0.16 })
            } else if hov {
                ColorRgba::hex_rgb(0x2897FF, 1.0)
            } else {
                blue
            },
        );
        p.draw_text(
            if busy {
                "Wait…"
            } else if net.connected {
                "Disconnect"
            } else {
                "Connect"
            },
            btn,
            9.5,
            true,
            0,
            white,
        );
        y += 40.0;
    }
    if state.wifi_networks.is_empty() {
        p.draw_text_regular(
            if !state.system.wifi_enabled {
                "Wi-Fi is turned off"
            } else if state.wifi_scanning {
                "Scanning nearby networks\u{2026}"
            } else {
                "No Wi-Fi networks found"
            },
            RectF::new(16.0, 80.0, w - 32.0, 24.0),
            11.5,
            0,
            muted,
        );
    }

    let adv = squish_rect(RectF::new(w - 126.0, h - 32.0, 112.0, 22.0), state.cp_pressed == Some(4));
    p.fill_rounded_rect(
        adv,
        8.0,
        ColorRgba::new(1.0, 1.0, 1.0, if state.cp_hovered == Some(4) { 0.18 } else { 0.08 }),
    );
    let adv_fg = if state.cp_hovered == Some(4) { white } else { muted };
    p.draw_ios_gear(adv.x + 14.0, adv.y + adv.h * 0.5, 4.6, adv_fg);
    p.draw_text_regular("More settings", RectF::new(adv.x + 22.0, adv.y, adv.w - 24.0, adv.h), 10.0, -1, adv_fg);
}

// ---------------------------------------------------------------------------- Bluetooth Popover

fn draw_bt_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);
    let cyan = ColorRgba::hex_rgb(0x38D6FF, 1.0);
    let phase = state.animations.eq_phase;

    p.draw_text("Bluetooth", RectF::new(16.0, 12.0, 96.0, 24.0), 15.0, true, -1, white);
    let tog = squish_rect(RectF::new(108.0, 13.0, 52.0, 22.0), state.cp_pressed == Some(1));
    let tog_hov = state.cp_hovered == Some(1);
    p.fill_rounded_rect(
        tog,
        11.0,
        if state.system.bluetooth_enabled {
            if tog_hov { ColorRgba::hex_rgb(0x2897FF, 1.0) } else { blue }
        } else if tog_hov {
            ColorRgba::new(1.0, 1.0, 1.0, 0.24)
        } else {
            ColorRgba::new(1.0, 1.0, 1.0, 0.14)
        },
    );
    p.draw_text(
        if state.system.bluetooth_enabled { "ON" } else { "OFF" },
        tog,
        10.0,
        true,
        0,
        white,
    );

    let ref_r = squish_rect(RectF::new(w - 110.0, 13.0, 68.0, 22.0), state.cp_pressed == Some(2));
    let ref_hov = state.cp_hovered == Some(2);
    let scan_pulse = 0.5 + 0.5 * (phase * 1.4).sin();
    p.fill_rounded_rect(
        ref_r,
        11.0,
        if state.bt_scanning {
            cyan.with_alpha(0.24 + 0.14 * scan_pulse)
        } else if ref_hov {
            ColorRgba::new(1.0, 1.0, 1.0, 0.22)
        } else {
            ColorRgba::new(1.0, 1.0, 1.0, 0.12)
        },
    );
    if state.bt_scanning || ref_hov {
        p.stroke_rounded_rect(
            ref_r,
            11.0,
            if state.bt_scanning { cyan.with_alpha(0.75) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.30) },
            1.0,
        );
    }
    let scan_fg = if state.bt_scanning { ColorRgba::hex_rgb(0x96F4FF, 1.0) } else { white };
    p.draw_ios_refresh(
        ref_r.x + 13.0,
        ref_r.y + ref_r.h * 0.5,
        4.4,
        scan_fg,
        if state.bt_scanning { phase * 2.4 } else { -0.4 },
    );
    p.draw_text(
        if state.bt_scanning { "Scan…" } else { "Scan" },
        RectF::new(ref_r.x + 20.0, ref_r.y, ref_r.w - 22.0, ref_r.h),
        9.5,
        true,
        0,
        scan_fg,
    );

    if state.bt_scanning || state.bt_busy_addr.is_some() {
        draw_scan_shimmer(p, w, phase);
    }

    let mut y = 50.0;
    for (idx, dev) in state.bt_devices.iter().take(6).enumerate() {
        let id = 10 + idx as u8;
        let hov = state.cp_hovered == Some(id);
        let prs = state.cp_pressed == Some(id);
        let busy = state.bt_busy_addr == Some(dev.address);
        let row = RectF::new(14.0, y, w - 28.0, 36.0);
        p.fill_rounded_rect(
            row,
            10.0,
            if dev.connected {
                blue.with_alpha(if hov { 0.32 } else { 0.24 })
            } else if hov {
                ColorRgba::new(1.0, 1.0, 1.0, 0.13)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.06)
            },
        );
        if hov || dev.connected {
            p.stroke_rounded_rect(
                row,
                10.0,
                if dev.connected { blue.with_alpha(0.45) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.18) },
                1.0,
            );
        }
        p.draw_bluetooth_icon(row.x + 18.0, row.y + 18.0, if dev.connected { blue } else { white });
        p.draw_text(&dev.name, RectF::new(row.x + 34.0, row.y + 3.0, row.w - 116.0, 17.0), 11.5, true, -1, white);
        p.draw_text_regular(
            if busy {
                "Updating…"
            } else if dev.connected {
                "Connected"
            } else {
                "Paired"
            },
            RectF::new(row.x + 34.0, row.y + 19.0, row.w - 116.0, 14.0),
            9.5,
            -1,
            if busy {
                cyan
            } else if dev.connected {
                ColorRgba::hex_rgb(0x30D158, 1.0)
            } else {
                muted
            },
        );

        let btn = squish_rect(RectF::new(row.right() - 74.0, row.y + 6.0, 68.0, 24.0), prs);
        p.fill_rounded_rect(
            btn,
            8.0,
            if busy {
                cyan.with_alpha(0.32 + 0.15 * scan_pulse)
            } else if dev.connected {
                ColorRgba::new(1.0, 1.0, 1.0, if hov { 0.26 } else { 0.16 })
            } else if hov {
                ColorRgba::hex_rgb(0x2897FF, 1.0)
            } else {
                blue
            },
        );
        p.draw_text(
            if busy {
                "Wait…"
            } else if dev.connected {
                "Disconnect"
            } else {
                "Connect"
            },
            btn,
            9.5,
            true,
            0,
            white,
        );
        y += 40.0;
    }
    if state.bt_devices.is_empty() {
        p.draw_text_regular(
            if !state.system.bluetooth_enabled {
                "Bluetooth is turned off"
            } else if state.bt_scanning {
                "Loading paired devices\u{2026}"
            } else {
                "No paired Bluetooth devices"
            },
            RectF::new(16.0, 80.0, w - 32.0, 24.0),
            11.5,
            0,
            muted,
        );
    }

    let adv = squish_rect(RectF::new(w - 126.0, h - 32.0, 112.0, 22.0), state.cp_pressed == Some(4));
    p.fill_rounded_rect(
        adv,
        8.0,
        ColorRgba::new(1.0, 1.0, 1.0, if state.cp_hovered == Some(4) { 0.18 } else { 0.08 }),
    );
    let adv_fg = if state.cp_hovered == Some(4) { white } else { muted };
    p.draw_ios_gear(adv.x + 14.0, adv.y + adv.h * 0.5, 4.6, adv_fg);
    p.draw_text_regular("More settings", RectF::new(adv.x + 22.0, adv.y, adv.w - 24.0, adv.h), 10.0, -1, adv_fg);
}

// ---------------------------------------------------------------------------- Audio Output Popover

fn draw_audio_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);

    p.draw_text("Sound Output", RectF::new(16.0, 12.0, 200.0, 24.0), 15.0, true, -1, white);
    let mut y = 48.0;
    for dev in state.audio_devices.iter().take(5) {
        let row = RectF::new(14.0, y, w - 28.0, 36.0);
        p.fill_rounded_rect(
            row,
            10.0,
            if dev.is_default {
                blue.with_alpha(0.28)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.06)
            },
        );
        p.draw_speaker_icon(row.x + 18.0, row.y + 18.0, false, if dev.is_default { blue } else { white });
        p.draw_text(&dev.name, RectF::new(row.x + 36.0, row.y, row.w - 64.0, row.h), 11.5, dev.is_default, -1, white);
        if dev.is_default {
            p.draw_text("\u{2713}", RectF::new(row.right() - 28.0, row.y, 20.0, row.h), 13.0, true, 0, blue);
        }
        y += 40.0;
    }
    if state.audio_devices.is_empty() {
        p.draw_text_regular("Loading output devices\u{2026}", RectF::new(16.0, 76.0, w - 32.0, 24.0), 11.5, 0, muted);
    }

    let adv = RectF::new(w - 126.0, h - 32.0, 112.0, 22.0);
    p.fill_rounded_rect(adv, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
    p.draw_text_regular("\u{2699} Sound settings", adv, 10.0, 0, muted);
}

// ---------------------------------------------------------------------------- Weather / Calendar / System

fn draw_weather_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32) {
    let wx = &state.weather;
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.98);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.80);

    p.draw_text(&state.config.weather_city, RectF::new(16.0, 12.0, 150.0, 24.0), 15.0, true, -1, white);
    let change_r = RectF::new(w - 36.0 - 64.0, 13.0, 58.0, 22.0);
    p.fill_rounded_rect(change_r, 11.0, ColorRgba::new(1.0, 1.0, 1.0, 0.14));
    p.draw_text("Change", change_r, 10.5, true, 0, white);

    p.draw_text(&format!("{:.0}\u{00B0}", wx.temp_c), RectF::new(16.0, 42.0, 100.0, 50.0), 40.0, true, -1, white);
    p.draw_weather_icon(w - 46.0, 66.0, 44.0, &wx.condition);
    p.draw_text_regular(
        &format!("{}  \u{00B7}  H {:.0}\u{00B0}  L {:.0}\u{00B0}", wx.condition, wx.high_c, wx.low_c),
        RectF::new(16.0, 92.0, w - 32.0, 18.0),
        11.5,
        -1,
        muted,
    );

    p.fill_rounded_rect(RectF::new(12.0, 116.0, w - 24.0, 70.0), 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.07));
    let n = wx.hourly.len().clamp(1, 6) as f32;
    let col_w = (w - 24.0) / n;
    for (i, hr) in wx.hourly.iter().take(6).enumerate() {
        let x = 12.0 + i as f32 * col_w;
        p.draw_text_regular(&hr.hour_label, RectF::new(x, 120.0, col_w, 14.0), 9.5, 0, muted);
        p.draw_weather_icon(x + col_w * 0.5, 148.0, 20.0, &hr.condition);
        p.draw_text(&format!("{:.0}\u{00B0}", hr.temp_c), RectF::new(x, 162.0, col_w, 20.0), 12.0, true, 0, white);
    }

    let mn = wx.daily.iter().map(|d| d.min_c).fold(f32::INFINITY, f32::min);
    let mx = wx.daily.iter().map(|d| d.max_c).fold(f32::NEG_INFINITY, f32::max);
    let range = (mx - mn).max(1.0);
    let bar_x = 108.0;
    let bar_w = w - 108.0 - 54.0;
    let mut y = 196.0;
    for d in wx.daily.iter().take(7) {
        p.draw_text(&d.day_label, RectF::new(16.0, y, 44.0, 20.0), 11.0, true, -1, white);
        p.draw_weather_icon(70.0, y + 10.0, 15.0, &d.condition);
        p.draw_text_regular(&format!("{:.0}\u{00B0}", d.min_c), RectF::new(82.0, y, 24.0, 20.0), 10.5, 1, muted);
        let track = RectF::new(bar_x + 2.0, y + 8.0, bar_w - 4.0, 4.0);
        p.fill_rounded_rect(track, 2.0, ColorRgba::new(1.0, 1.0, 1.0, 0.14));
        let x0 = track.x + (d.min_c - mn) / range * track.w;
        let x1 = track.x + (d.max_c - mn) / range * track.w;
        p.fill_rounded_rect(
            RectF::new(x0, track.y, (x1 - x0).max(4.0), track.h),
            2.0,
            ColorRgba::hex_rgb(0xFF9F0A, 1.0),
        );
        p.draw_text(&format!("{:.0}\u{00B0}", d.max_c), RectF::new(w - 50.0, y, 34.0, 20.0), 11.0, true, 1, white);
        y += 21.5;
    }
}

fn draw_calendar_popover(p: &WidgetPainter<'_>, state: &DockState, year: i32, month: u32, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.98);
    let muted = ColorRgba::hex_rgb(0x94A3B8, 0.92);
    let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);
    let today = Local::now().date_naive();

    let month_name = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ][(month.clamp(1, 12) - 1) as usize];

    p.draw_text(&format!("{month_name} {year}"), RectF::new(18.0, 12.0, 170.0, 26.0), 15.5, true, -1, white);
    for (r, txt) in [
        (RectF::new(196.0, 14.0, 24.0, 24.0), "\u{2039}"),
        (RectF::new(224.0, 14.0, 52.0, 24.0), "Today"),
        (RectF::new(280.0, 14.0, 24.0, 24.0), "\u{203A}"),
    ] {
        p.fill_rounded_rect(r, 7.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
        p.draw_text(txt, r, 11.0, true, 0, white);
    }

    let cell_w = 40.0;
    let cell_h = 36.0;
    let grid_x = 16.0;
    for (i, d) in ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"].iter().enumerate() {
        p.draw_text_regular(d, RectF::new(grid_x + i as f32 * cell_w, 46.0, cell_w, 16.0), 9.0, 0, muted);
    }
    if let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) {
        let start_col = first.weekday().num_days_from_monday() as usize;
        let next_m = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1)
        };
        let days = next_m.map(|nm| (nm - first).num_days() as u32).unwrap_or(30);
        for day in 1..=days {
            let slot = start_col + (day - 1) as usize;
            let cx = grid_x + (slot % 7) as f32 * cell_w;
            let cy = 66.0 + (slot / 7) as f32 * cell_h;
            let is_today = today.year() == year && today.month() == month && today.day() == day;
            if is_today {
                p.fill_circle(cx + cell_w * 0.5, cy + cell_h * 0.5 - 2.0, 14.0, blue);
            }
            p.draw_text(&format!("{day}"), RectF::new(cx, cy - 2.0, cell_w, cell_h), 11.5, is_today, 0, white);
            let key = format!("{year:04}-{month:02}-{day:02}");
            if state.config.events.iter().any(|e| e.date == key) {
                p.fill_circle(cx + cell_w * 0.5, cy + cell_h - 6.0, 2.0, if is_today { white } else { blue });
            }
        }
    }

    p.fill_rounded_rect(
        RectF::new(CAL_RIGHT_X - 6.0, 44.0, w - CAL_RIGHT_X - 6.0, h - 56.0),
        12.0,
        ColorRgba::new(1.0, 1.0, 1.0, 0.06),
    );
    let events = todays_events(state);
    p.draw_text(
        &format!("Today \u{00B7} {} event{}", events.len(), if events.len() == 1 { "" } else { "s" }),
        RectF::new(CAL_RIGHT_X, 14.0, 150.0, 24.0),
        12.0,
        true,
        -1,
        white,
    );
    for (row, (_, ev)) in events.iter().take(CAL_MAX_ROWS).enumerate() {
        let y = CAL_ROWS_Y + row as f32 * CAL_ROW_H;
        let col = ColorRgba::hex_rgb(EVENT_COLORS[(ev.color as usize) % 5], 1.0);
        p.fill_rounded_rect(RectF::new(CAL_RIGHT_X, y + 4.0, 3.0, 26.0), 1.5, col);
        p.draw_text(&ev.time, RectF::new(CAL_RIGHT_X + 10.0, y + 2.0, 60.0, 15.0), 10.5, true, -1, col);
        p.draw_text(&ev.title, RectF::new(CAL_RIGHT_X + 10.0, y + 16.0, w - CAL_RIGHT_X - 50.0, 16.0), 11.0, false, -1, white);
        p.draw_text_regular("\u{00D7}", RectF::new(w - 38.0, y + 6.0, 20.0, 22.0), 13.0, 0, muted);
    }

    let input = calendar_input_rect(w, h);
    p.fill_rounded_rect(input, 9.0, ColorRgba::new(1.0, 1.0, 1.0, 0.09));
    if state.calendar_input_active {
        p.stroke_rounded_rect(input, 9.0, blue, 1.3);
    }
    let shown = if state.calendar_input.is_empty() && !state.calendar_input_active {
        "New event today".to_string()
    } else if state.calendar_input_active {
        format!("{}|", state.calendar_input)
    } else {
        state.calendar_input.clone()
    };
    p.draw_text_regular(
        &shown,
        RectF::new(input.x + 10.0, input.y, input.w - 16.0, input.h),
        11.0,
        -1,
        if state.calendar_input.is_empty() && !state.calendar_input_active { muted } else { white },
    );
    let add = calendar_add_rect(w, h);
    p.fill_rounded_rect(add, 9.0, blue);
    p.draw_text("+", add, 16.0, true, 0, ColorRgba::hex_rgb(0xFFFFFF, 1.0));
}

fn calendar_input_rect(w: f32, h: f32) -> RectF {
    RectF::new(CAL_RIGHT_X, h - 44.0, w - CAL_RIGHT_X - 50.0, 30.0)
}

fn calendar_add_rect(w: f32, h: f32) -> RectF {
    RectF::new(w - 44.0, h - 44.0, 30.0, 30.0)
}

fn draw_system_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32) {
    let sys = &state.system;
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.98);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.80);
    p.draw_text("System Monitor", RectF::new(18.0, 12.0, 240.0, 26.0), 15.0, true, -1, white);

    let disk = if sys.disk_total_gb > 0.1 { sys.disk_used_gb / sys.disk_total_gb } else { 0.0 };
    let rows = [
        ("CPU", format!("{}%  \u{00B7}  {:.0}\u{00B0}C", sys.cpu_percent, sys.cpu_temp_c), sys.cpu_percent as f32 / 100.0, 0x0A84FFu32),
        ("Memory", format!("{:.1} / {:.1} GB", sys.ram_used_gb, sys.ram_total_gb), sys.ram_percent as f32 / 100.0, 0x30D158),
        ("Disk C:", format!("{:.0} / {:.0} GB", sys.disk_used_gb, sys.disk_total_gb), disk, 0x64D2FF),
        ("Network", format!("\u{2193} {:.1} KB/s   \u{2191} {:.1} KB/s", sys.net_down_kbps, sys.net_up_kbps), ((sys.net_down_kbps + sys.net_up_kbps) / 5000.0).clamp(0.03, 1.0), 0xBF5AF2),
        ("Battery", format!("{}% {}", sys.battery_percent, if sys.battery_charging { "charging" } else { "" }), sys.battery_percent as f32 / 100.0, 0xFF9F0A),
    ];
    let mut y = 52.0;
    for (label, val, pct, col) in rows {
        p.draw_text(label, RectF::new(18.0, y, 120.0, 18.0), 12.0, true, -1, white);
        p.draw_text_regular(&val, RectF::new(130.0, y, w - 150.0, 18.0), 11.0, 1, muted);
        let bar = RectF::new(18.0, y + 23.0, w - 36.0, 5.0);
        p.fill_rounded_rect(bar, 2.5, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
        p.fill_rounded_rect(RectF::new(bar.x, bar.y, (bar.w * pct.clamp(0.02, 1.0)).max(5.0), bar.h), 2.5, ColorRgba::hex_rgb(col, 1.0));
        y += 48.0;
    }
}

fn draw_screentime_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.98);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.80);
    let secs = state.screen_time.total_seconds_today;
    p.draw_text(&format!("Screen Time \u{00B7} {}h {:02}m", secs / 3600, (secs % 3600) / 60), RectF::new(18.0, 12.0, w - 60.0, 26.0), 14.5, true, -1, white);
    let total = secs.max(1) as f32;
    let mut y = 52.0;
    for app in state.screen_time.top_apps.iter().take(6) {
        let pct = (app.seconds as f32 / total).clamp(0.03, 1.0);
        p.draw_text(&app.app_name, RectF::new(18.0, y, 180.0, 18.0), 12.0, true, -1, white);
        p.draw_text_regular(&format!("{}m", app.seconds / 60), RectF::new(w - 90.0, y, 70.0, 18.0), 11.0, 1, muted);
        let bar = RectF::new(18.0, y + 22.0, w - 36.0, 5.0);
        p.fill_rounded_rect(bar, 2.5, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
        p.fill_rounded_rect(RectF::new(bar.x, bar.y, bar.w * pct, bar.h), 2.5, ColorRgba::hex_rgb(0x0A84FF, 1.0));
        y += 40.0;
    }
}

fn draw_media_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.98);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.80);
    p.draw_text("Now Playing", RectF::new(18.0, 12.0, 240.0, 26.0), 14.5, true, -1, white);
    p.draw_text(if state.media.title.is_empty() { "No active media session" } else { &state.media.title }, RectF::new(18.0, 70.0, w - 36.0, 28.0), 16.0, true, 0, white);
    p.draw_text_regular(&state.media.artist, RectF::new(18.0, 100.0, w - 36.0, 22.0), 12.5, 0, muted);
}

// ---------------------------------------------------------------------------- Liquid Glass Control Panel (Refined Obsidian Glass)

fn shrink_rect(r: RectF, factor: f32) -> RectF {
    let nw = r.w * factor;
    let nh = r.h * factor;
    RectF::new(r.x + (r.w - nw) * 0.5, r.y + (r.h - nh) * 0.5, nw, nh)
}

fn draw_liquid_pill(
    p: &WidgetPainter<'_>,
    r: RectF,
    radius: f32,
    active_tint: Option<ColorRgba>,
    hovered: bool,
    pressed: bool,
) -> RectF {
    let dr = if pressed { shrink_rect(r, 0.93) } else { r };
    let rad = if pressed { radius * 0.93 } else { radius };

    // Soft floating drop shadow
    p.fill_rounded_rect(
        RectF::new(dr.x, dr.y + 3.0, dr.w, dr.h),
        rad,
        ColorRgba::new(0.0, 0.0, 0.0, 0.36),
    );

    if let Some(tint) = active_tint {
        let boost = if pressed { 0.14 } else if hovered { 0.08 } else { 0.0 };
        let top = ColorRgba::new(
            (tint.r + 0.12 + boost).min(1.0),
            (tint.g + 0.12 + boost).min(1.0),
            (tint.b + 0.12 + boost).min(1.0),
            0.90,
        );
        let bot = ColorRgba::new(
            (tint.r * 0.78 + boost).min(1.0),
            (tint.g * 0.78 + boost).min(1.0),
            (tint.b * 0.78 + boost).min(1.0),
            0.94,
        );
        p.fill_rounded_rect_vgrad(dr, rad, top, bot);
        p.stroke_rounded_rect_vgrad(
            RectF::new(dr.x + 0.5, dr.y + 0.5, dr.w - 1.0, dr.h - 1.0),
            rad,
            ColorRgba::new(1.0, 1.0, 1.0, if hovered { 0.52 } else { 0.34 }),
            ColorRgba::new(1.0, 1.0, 1.0, 0.08),
            0.85,
        );
    } else {
        let lift = if pressed { 0.12 } else if hovered { 0.07 } else { 0.0 };
        p.fill_rounded_rect_vgrad(
            dr,
            rad,
            ColorRgba::new(0.11 + lift, 0.13 + lift, 0.19 + lift, 0.82),
            ColorRgba::new(0.05 + lift * 0.5, 0.07 + lift * 0.5, 0.11 + lift * 0.5, 0.88),
        );
        p.stroke_rounded_rect_vgrad(
            RectF::new(dr.x + 0.5, dr.y + 0.5, dr.w - 1.0, dr.h - 1.0),
            rad,
            ColorRgba::new(1.0, 1.0, 1.0, if pressed { 0.48 } else if hovered { 0.34 } else { 0.18 }),
            ColorRgba::new(1.0, 1.0, 1.0, 0.04),
            0.85,
        );
    }
    dr
}

fn draw_sun_icon(p: &WidgetPainter<'_>, cx: f32, cy: f32, r: f32, col: ColorRgba) {
    p.stroke_circle(cx, cy, r, col, 1.3);
    for i in 0..8 {
        let a = (i as f32 * 45.0).to_radians();
        p.draw_line(
            cx + a.cos() * (r + 2.0),
            cy + a.sin() * (r + 2.0),
            cx + a.cos() * (r + 3.8),
            cy + a.sin() * (r + 3.8),
            col,
            1.2,
        );
    }
}

pub fn cp_control_at(px: f32, py: f32) -> Option<u8> {
    if RectF::new(12.0, 12.0, 154.0, 66.0).contains(px, py) {
        return Some(0);
    }
    if RectF::new(12.0, 90.0, 66.0, 66.0).contains(px, py) {
        return Some(1);
    }
    if RectF::new(100.0, 90.0, 66.0, 66.0).contains(px, py) {
        return Some(2);
    }
    if RectF::new(186.0, 114.0, 44.0, 40.0).contains(px, py) {
        return Some(3);
    }
    if RectF::new(233.0, 114.0, 44.0, 40.0).contains(px, py) {
        return Some(4);
    }
    if RectF::new(280.0, 114.0, 44.0, 40.0).contains(px, py) {
        return Some(5);
    }
    if RectF::new(12.0, 168.0, 154.0, 66.0).contains(px, py) {
        return Some(6);
    }
    if RectF::new(178.0, 168.0, 66.0, 66.0).contains(px, py) {
        return Some(7);
    }
    if RectF::new(266.0, 168.0, 66.0, 66.0).contains(px, py) {
        return Some(8);
    }
    if RectF::new(14.0, 348.0, 36.0, 36.0).contains(px, py) {
        return Some(9);
    }
    if RectF::new(292.0, 346.0, 38.0, 38.0).contains(px, py) {
        return Some(10);
    }
    if RectF::new(12.0, 402.0, 154.0, 62.0).contains(px, py) {
        return Some(11);
    }
    if RectF::new(178.0, 402.0, 154.0, 62.0).contains(px, py) {
        return Some(12);
    }
    let circ_y = 476.0;
    let circ_d = 64.0;
    let circ_gap = 21.33;
    for i in 0..4u8 {
        let cx_x = 12.0 + i as f32 * (circ_d + circ_gap);
        if RectF::new(cx_x, circ_y, circ_d, circ_d).contains(px, py) {
            return Some(13 + i);
        }
    }
    None
}

fn draw_control_panel_popover(p: &WidgetPainter<'_>, state: &DockState, _w: f32, _h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.97);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);
    let purple = ColorRgba::hex_rgb(0x8B5CF6, 1.0);
    let hov = |id: u8| state.cp_hovered == Some(id);
    let prs = |id: u8| state.cp_pressed == Some(id);

    // ================= ROW 1 & 2: LEFT (Wi-Fi pill + 2 TRUE 66x66 circles) | RIGHT (Now Playing) =================

    // 0. Wi-Fi wide pill (12, 12, 154x66)
    let wifi_r = draw_liquid_pill(p, RectF::new(12.0, 12.0, 154.0, 66.0), 33.0, None, hov(0), prs(0));
    let wf_cx = wifi_r.x + 31.0;
    let wf_cy = wifi_r.y + wifi_r.h * 0.5;
    p.fill_circle(
        wf_cx,
        wf_cy,
        20.0,
        if state.system.wifi_enabled { blue } else { ColorRgba::new(1.0, 1.0, 1.0, 0.14) },
    );
    p.draw_wifi_icon(wf_cx, wf_cy, white);
    p.draw_text("Wi-Fi", RectF::new(wifi_r.x + 58.0, wifi_r.y + 15.0, 88.0, 18.0), 12.0, true, -1, white);
    let ssid = if !state.system.wifi_enabled {
        "Off"
    } else {
        state
            .wifi_networks
            .iter()
            .find(|n| n.connected)
            .map(|n| n.ssid.as_str())
            .unwrap_or("Connected")
    };
    p.draw_text_regular(ssid, RectF::new(wifi_r.x + 58.0, wifi_r.y + 34.0, 84.0, 16.0), 10.0, -1, muted);

    // 1. Bluetooth TRUE 66x66 circle (12, 90)
    let bt_r = draw_liquid_pill(
        p,
        RectF::new(12.0, 90.0, 66.0, 66.0),
        33.0,
        if state.system.bluetooth_enabled { Some(blue) } else { None },
        hov(1),
        prs(1),
    );
    p.draw_bluetooth_icon(bt_r.x + bt_r.w * 0.5, bt_r.y + bt_r.h * 0.5, white);

    // 2. Wi-Fi Networks / Hotspot TRUE 66x66 circle (100, 90)
    let net_r = draw_liquid_pill(
        p,
        RectF::new(100.0, 90.0, 66.0, 66.0),
        33.0,
        if state.system.wifi_enabled { Some(ColorRgba::hex_rgb(0x2563EB, 1.0)) } else { None },
        hov(2),
        prs(2),
    );
    let ncx = net_r.x + net_r.w * 0.5;
    let ncy = net_r.y + net_r.h * 0.5;
    p.stroke_circle(ncx, ncy, 12.0, white, 1.7);
    p.stroke_circle(ncx, ncy, 7.2, white, 1.7);
    p.fill_circle(ncx, ncy, 2.4, white);

    // Right column: Now Playing Square Card (178, 12, 154x144, r=26)
    let med_r = draw_liquid_pill(p, RectF::new(178.0, 12.0, 154.0, 144.0), 26.0, None, false, false);
    let art_r = RectF::new(med_r.x + 14.0, med_r.y + 14.0, 44.0, 44.0);
    if let Some(art) = &state.media.cover {
        p.draw_bitmap_rgba(art_r, art, 1.0);
    } else {
        p.fill_rounded_rect(art_r, 11.0, ColorRgba::new(1.0, 1.0, 1.0, 0.14));
        p.draw_text("\u{266B}", art_r, 18.0, true, 0, white);
    }
    let m_title = if state.media.title.is_empty() { "Not Playing" } else { &state.media.title };
    let m_artist = if state.media.artist.is_empty() { "Windows Media" } else { &state.media.artist };
    p.draw_text(m_title, RectF::new(med_r.x + 14.0, med_r.y + 66.0, med_r.w - 28.0, 18.0), 11.5, true, -1, white);
    p.draw_text_regular(m_artist, RectF::new(med_r.x + 14.0, med_r.y + 84.0, med_r.w - 28.0, 15.0), 9.5, -1, muted);

    let mcy = med_r.bottom() - 23.0;
    for (idx, (mx, glyph)) in [
        (med_r.x + 32.0, 0u8),
        (med_r.x + med_r.w * 0.5, if state.media.playing { 2 } else { 1 }),
        (med_r.right() - 32.0, 3),
    ]
    .iter()
    .enumerate()
    {
        let cid = 3 + idx as u8;
        let cr = if prs(cid) { 12.5 } else if idx == 1 { 15.5 } else { 13.5 };
        p.fill_circle(
            *mx,
            mcy,
            cr,
            ColorRgba::new(1.0, 1.0, 1.0, if prs(cid) { 0.34 } else if hov(cid) { 0.24 } else if idx == 1 { 0.16 } else { 0.08 }),
        );
        p.draw_media_glyph(*glyph, *mx, mcy, white);
    }

    // ================= ROW 3: Focus/Zen Pill + Auto-Hide Circle + Customize Circle =================
    let foc_r = draw_liquid_pill(
        p,
        RectF::new(12.0, 168.0, 154.0, 66.0),
        33.0,
        if state.desktop_zen { Some(purple) } else { None },
        hov(6),
        prs(6),
    );
    p.fill_circle(
        foc_r.x + 31.0,
        foc_r.y + foc_r.h * 0.5,
        19.0,
        if state.desktop_zen {
            ColorRgba::new(1.0, 1.0, 1.0, 0.24)
        } else {
            purple.with_alpha(0.32)
        },
    );
    p.draw_text("\u{263D}", RectF::new(foc_r.x + 12.0, foc_r.y + 14.0, 38.0, 38.0), 15.0, true, 0, white);
    p.draw_text("Focus", RectF::new(foc_r.x + 58.0, foc_r.y + 15.0, 86.0, 18.0), 12.0, true, -1, white);
    p.draw_text_regular(
        if state.desktop_zen { "Zen On" } else { "Off" },
        RectF::new(foc_r.x + 58.0, foc_r.y + 34.0, 86.0, 16.0),
        10.0,
        -1,
        if state.desktop_zen { white } else { muted },
    );

    let ah_r = draw_liquid_pill(
        p,
        RectF::new(178.0, 168.0, 66.0, 66.0),
        33.0,
        if state.config.auto_hide { Some(blue) } else { None },
        hov(7),
        prs(7),
    );
    let ah_cx = ah_r.x + ah_r.w * 0.5;
    let ah_cy = ah_r.y + ah_r.h * 0.5;
    p.stroke_rounded_rect(RectF::new(ah_cx - 6.0, ah_cy - 9.0, 19.0, 18.0), 4.0, white, 1.7);
    p.fill_rounded_rect(RectF::new(ah_cx - 13.0, ah_cy - 7.0, 4.0, 4.0), 1.5, white);
    p.fill_rounded_rect(RectF::new(ah_cx - 13.0, ah_cy - 1.5, 4.0, 4.0), 1.5, white);
    p.fill_rounded_rect(RectF::new(ah_cx - 13.0, ah_cy + 4.0, 4.0, 4.0), 1.5, white);

    let cust_r = draw_liquid_pill(p, RectF::new(266.0, 168.0, 66.0, 66.0), 33.0, None, hov(8), prs(8));
    let c_cx = cust_r.x + cust_r.w * 0.5;
    let c_cy = cust_r.y + cust_r.h * 0.5;
    p.stroke_rounded_rect(RectF::new(c_cx - 11.0, c_cy - 9.0, 16.0, 13.0), 3.0, white, 1.6);
    p.stroke_rounded_rect(RectF::new(c_cx - 4.0, c_cy - 3.0, 16.0, 13.0), 3.0, white, 1.6);

    // ================= ROW 4: Display Brightness Liquid Glass Capsule =================
    let br_r = draw_liquid_pill(p, RectF::new(12.0, 246.0, 320.0, 66.0), 24.0, None, false, false);
    p.draw_text("Display", RectF::new(br_r.x + 16.0, br_r.y + 9.0, 120.0, 18.0), 12.0, true, -1, white);
    p.draw_text_regular(
        &format!("{}%", state.system.brightness_percent),
        RectF::new(br_r.right() - 56.0, br_r.y + 9.0, 40.0, 18.0),
        10.5,
        1,
        muted,
    );
    draw_sun_icon(p, br_r.x + 22.0, br_r.y + 44.0, 3.0, muted);
    draw_sun_icon(p, br_r.right() - 22.0, br_r.y + 44.0, 4.2, white);
    let br_bar = RectF::new(br_r.x + 38.0, br_r.y + 39.0, br_r.w - 76.0, 10.0);
    p.fill_rounded_rect(br_bar, 5.0, ColorRgba::new(0.0, 0.0, 0.0, 0.42));
    let br_ratio = (state.system.brightness_percent as f32 / 100.0).clamp(0.0, 1.0);
    let br_fw = (br_bar.w * br_ratio).max(10.0);
    p.fill_rounded_rect_vgrad(
        RectF::new(br_bar.x, br_bar.y, br_fw, br_bar.h),
        5.0,
        ColorRgba::hex_rgb(0xFFFFFF, 0.94),
        ColorRgba::hex_rgb(0xD8E4F2, 0.88),
    );
    let br_tx = (br_bar.x + br_bar.w * br_ratio - 18.0).clamp(br_bar.x - 2.0, br_bar.right() - 34.0);
    p.fill_rounded_rect(RectF::new(br_tx, br_bar.y - 5.0, 36.0, 20.0), 10.0, ColorRgba::hex_rgb(0xFFFFFF, 0.98));

    // ================= ROW 5: Sound Volume Liquid Glass Capsule =================
    let vol_r = draw_liquid_pill(p, RectF::new(12.0, 324.0, 320.0, 66.0), 24.0, None, false, false);
    p.draw_text("Sound", RectF::new(vol_r.x + 16.0, vol_r.y + 9.0, 120.0, 18.0), 12.0, true, -1, white);
    let vol_txt = if state.media.muted {
        "Muted".to_string()
    } else {
        format!("{}%", state.media.volume_percent)
    };
    p.draw_text_regular(&vol_txt, RectF::new(vol_r.right() - 90.0, vol_r.y + 9.0, 44.0, 18.0), 10.5, 1, muted);
    if hov(9) || prs(9) {
        p.fill_circle(vol_r.x + 22.0, vol_r.y + 44.0, 13.0, ColorRgba::new(1.0, 1.0, 1.0, 0.16));
    }
    p.draw_speaker_icon(vol_r.x + 22.0, vol_r.y + 44.0, state.media.muted, white);

    let vol_bar = RectF::new(vol_r.x + 38.0, vol_r.y + 39.0, vol_r.w - 104.0, 10.0);
    p.fill_rounded_rect(vol_bar, 5.0, ColorRgba::new(0.0, 0.0, 0.0, 0.42));
    let vol_ratio = (state.media.volume_percent as f32 / 100.0).clamp(0.0, 1.0);
    let vol_fw = (vol_bar.w * vol_ratio).max(10.0);
    if state.media.muted {
        p.fill_rounded_rect(RectF::new(vol_bar.x, vol_bar.y, vol_fw, vol_bar.h), 5.0, ColorRgba::new(1.0, 1.0, 1.0, 0.28));
    } else {
        p.fill_rounded_rect_vgrad(
            RectF::new(vol_bar.x, vol_bar.y, vol_fw, vol_bar.h),
            5.0,
            ColorRgba::hex_rgb(0x47A8FF, 0.98),
            ColorRgba::hex_rgb(0x0A78FF, 0.98),
        );
    }
    let vol_tx = (vol_bar.x + vol_bar.w * vol_ratio - 18.0).clamp(vol_bar.x - 2.0, vol_bar.right() - 34.0);
    p.fill_rounded_rect(RectF::new(vol_tx, vol_bar.y - 5.0, 36.0, 20.0), 10.0, ColorRgba::hex_rgb(0xFFFFFF, 0.98));

    let air_cx = vol_r.right() - 26.0;
    let air_cy = vol_r.y + 44.0;
    p.fill_circle(
        air_cx,
        air_cy,
        if prs(10) { 13.0 } else { 14.5 },
        ColorRgba::new(1.0, 1.0, 1.0, if prs(10) { 0.30 } else if hov(10) { 0.22 } else { 0.12 }),
    );
    p.stroke_circle(air_cx, air_cy - 1.0, 6.0, white, 1.4);
    p.fill_polygon(&[(air_cx, air_cy + 1.0), (air_cx - 4.2, air_cy + 6.0), (air_cx + 4.2, air_cy + 6.0)], white);

    // ================= ROW 6: Theme Pill + Settings Pill =================
    let th_r = draw_liquid_pill(p, RectF::new(12.0, 402.0, 154.0, 62.0), 31.0, None, hov(11), prs(11));
    p.stroke_circle(th_r.x + 30.0, th_r.y + th_r.h * 0.5, 10.0, white, 1.7);
    p.fill_circle(th_r.x + 30.0, th_r.y + th_r.h * 0.5, 4.5, white);
    p.draw_text("Theme", RectF::new(th_r.x + 52.0, th_r.y + 14.0, 92.0, 16.0), 12.0, true, -1, white);
    p.draw_text_regular(state.config.theme.display_name(), RectF::new(th_r.x + 52.0, th_r.y + 31.0, 92.0, 16.0), 10.0, -1, muted);

    let set_r = draw_liquid_pill(p, RectF::new(178.0, 402.0, 154.0, 62.0), 31.0, None, hov(12), prs(12));
    for (i, bh) in [9.0, 17.0, 13.0, 19.0, 9.0].iter().enumerate() {
        let bx = set_r.x + 20.0 + i as f32 * 4.8;
        p.fill_rounded_rect(RectF::new(bx, set_r.y + set_r.h * 0.5 - bh * 0.5, 2.3, *bh), 1.1, white);
    }
    p.draw_text("Settings", RectF::new(set_r.x + 54.0, set_r.y + 14.0, 90.0, 16.0), 12.0, true, -1, white);
    p.draw_text_regular("Windows", RectF::new(set_r.x + 54.0, set_r.y + 31.0, 90.0, 16.0), 10.0, -1, muted);

    // ================= ROW 7: Four TRUE 64x64 Utility Circles =================
    let circ_y = 476.0;
    let circ_d = 64.0;
    let circ_gap = 21.33;
    for i in 0..4u8 {
        let cx_x = 12.0 + i as f32 * (circ_d + circ_gap);
        let cid = 13 + i;
        let cr = draw_liquid_pill(p, RectF::new(cx_x, circ_y, circ_d, circ_d), 32.0, None, hov(cid), prs(cid));
        let cx = cr.x + cr.w * 0.5;
        let cy = cr.y + cr.h * 0.5;
        match i {
            0 => {
                p.stroke_circle(cx, cy + 2.0, 10.5, white, 1.7);
                p.draw_line(cx, cy + 2.0, cx + 4.2, cy - 3.2, white, 1.7);
                p.draw_line(cx - 3.5, cy - 11.0, cx + 3.5, cy - 11.0, white, 1.7);
            }
            1 => {
                p.stroke_rounded_rect(RectF::new(cx - 8.5, cy - 10.5, 17.0, 21.0), 3.5, white, 1.6);
                p.fill_rounded_rect(RectF::new(cx - 5.2, cy - 7.0, 10.4, 3.8), 1.0, white);
                for gy in 0..2 {
                    for gx in 0..3 {
                        p.fill_circle(cx - 3.8 + gx as f32 * 3.8, cy + 1.0 + gy as f32 * 4.2, 1.2, white);
                    }
                }
            }
            2 => {
                p.stroke_rounded_rect(RectF::new(cx - 8.5, cy - 1.0, 17.0, 12.0), 3.2, white, 1.6);
                p.stroke_circle(cx, cy - 4.8, 5.2, white, 1.6);
                p.fill_circle(cx, cy + 4.8, 1.9, white);
            }
            _ => {
                p.stroke_rounded_rect(RectF::new(cx - 10.5, cy - 8.0, 21.0, 16.0), 4.0, white, 1.6);
                p.stroke_circle(cx, cy, 4.0, white, 1.6);
            }
        }
    }
}

fn draw_tray_overflow_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let cyan = ColorRgba::hex_rgb(0x38D6FF, 1.0);

    p.draw_text("System Tray", RectF::new(16.0, 12.0, 140.0, 24.0), 15.0, true, -1, white);
    let ref_r = RectF::new(w - 104.0, 13.0, 60.0, 22.0);
    p.fill_rounded_rect(ref_r, 11.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
    p.draw_text("Refresh", ref_r, 9.5, true, 0, white);

    if state.tray_apps.is_empty() {
        p.draw_text_regular(
            "No background tray apps detected",
            RectF::new(16.0, 110.0, w - 32.0, 24.0),
            11.5,
            0,
            muted,
        );
    } else {
        let cols = 3usize;
        let cw = (w - 28.0 - 16.0) / 3.0;
        let ch = 64.0;
        for (i, app) in state.tray_apps.iter().take(9).enumerate() {
            let x = 14.0 + (i % cols) as f32 * (cw + 8.0);
            let y = 48.0 + (i / cols) as f32 * (ch + 8.0);
            let r = RectF::new(x, y, cw, ch);
            p.fill_rounded_rect(r, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
            p.stroke_rounded_rect(r, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.14), 0.9);
            let ic = RectF::new(r.x + (r.w - 26.0) * 0.5, r.y + 9.0, 26.0, 26.0);
            if let Some(icon) = &app.icon {
                p.draw_bitmap_rgba(ic, icon, 1.0);
            } else {
                p.draw_ios_app_fallback_icon(ic, &app.name, &app.exe_path);
            }
            p.draw_text_regular(
                &app.name,
                RectF::new(r.x + 4.0, r.y + 40.0, r.w - 8.0, 18.0),
                9.5,
                0,
                white,
            );
        }
    }

    let adv = RectF::new(w - 134.0, h - 32.0, 120.0, 22.0);
    p.fill_rounded_rect(adv, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
    p.draw_text_regular("\u{2699} Tray settings", adv, 10.0, 0, muted);
}

fn draw_clipboard_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let cyan = ColorRgba::hex_rgb(0x38D6FF, 1.0);
    let green = ColorRgba::hex_rgb(0x30D158, 1.0);

    p.draw_ios_clipboard(24.0, 24.0, 14.0, cyan);
    p.draw_text("Clipboard History", RectF::new(36.0, 12.0, 160.0, 24.0), 14.5, true, -1, white);
    let clr = RectF::new(w - 114.0, 13.0, 70.0, 22.0);
    p.fill_rounded_rect(clr, 11.0, ColorRgba::hex_rgb(0xFF453A, 0.24));
    p.draw_ios_trash(clr.x + 12.0, clr.y + 11.0, 9.5, ColorRgba::hex_rgb(0xFF8A80, 1.0));
    p.draw_text("Clear", RectF::new(clr.x + 20.0, clr.y, clr.w - 22.0, clr.h), 9.5, true, 0, ColorRgba::hex_rgb(0xFF8A80, 1.0));

    let mut y = 48.0;
    for (i, entry) in state.clipboard_history.iter().take(7).enumerate() {
        let row = RectF::new(14.0, y, w - 28.0, 36.0);
        let copied = state
            .clipboard_copied_idx
            .map(|(idx, at)| idx == i && at.elapsed().as_secs_f32() < 1.5)
            .unwrap_or(false);
        p.fill_rounded_rect(
            row,
            10.0,
            if copied {
                green.with_alpha(0.24)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.07)
            },
        );
        p.stroke_rounded_rect(
            row,
            10.0,
            if copied { green.with_alpha(0.6) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.12) },
            0.9,
        );
        let single_line = entry.replace(['\r', '\n'], " ");
        let preview: String = single_line.chars().take(42).collect();
        p.draw_text_regular(
            &preview,
            RectF::new(row.x + 10.0, row.y, row.w - 72.0, row.h),
            10.5,
            -1,
            white,
        );
        let btn = RectF::new(row.right() - 56.0, row.y + 7.0, 48.0, 22.0);
        p.fill_rounded_rect(
            btn,
            7.0,
            if copied { green.with_alpha(0.85) } else { cyan.with_alpha(0.26) },
        );
        p.draw_text(
            if copied { "Copied" } else { "Copy" },
            btn,
            9.2,
            true,
            0,
            white,
        );
        y += 40.0;
    }

    if state.clipboard_history.is_empty() {
        p.draw_text_regular(
            "Copy any text or file — saved here automatically (up to 20 items)",
            RectF::new(20.0, 130.0, w - 40.0, 44.0),
            11.0,
            0,
            muted,
        );
    }

    p.draw_text_regular(
        "Shortcut: Win + Shift + V  ·  Click any row to copy",
        RectF::new(16.0, h - 26.0, w - 32.0, 18.0),
        9.5,
        0,
        muted,
    );
}

fn draw_quick_note_popover(p: &WidgetPainter<'_>, state: &DockState, w: f32, h: f32) {
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.78);
    let cyan = ColorRgba::hex_rgb(0x38D6FF, 1.0);

    p.draw_text("Pani Quick Note", RectF::new(16.0, 12.0, 180.0, 24.0), 14.5, true, -1, cyan);
    let box_r = RectF::new(14.0, 46.0, w - 28.0, 68.0);
    p.fill_rounded_rect(box_r, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
    p.stroke_rounded_rect(box_r, 12.0, cyan.with_alpha(0.55), 1.1);
    let display = if state.quick_note_input.is_empty() {
        "Type a quick sticky note & press Enter…"
    } else {
        &state.quick_note_input
    };
    p.draw_text_regular(
        display,
        RectF::new(box_r.x + 10.0, box_r.y + 8.0, box_r.w - 20.0, box_r.h - 16.0),
        11.2,
        -1,
        if state.quick_note_input.is_empty() { muted } else { white },
    );

    let save_r = RectF::new(w - 92.0, h - 38.0, 78.0, 26.0);
    p.fill_rounded_rect(save_r, 10.0, ColorRgba::hex_rgb(0x0A84FF, 0.92));
    p.draw_text("Save", save_r, 10.5, true, 0, white);
    p.draw_text_regular(
        "Saved to Sticky Note widget",
        RectF::new(16.0, h - 34.0, 180.0, 20.0),
        9.5,
        -1,
        muted,
    );
}

// ---------------------------------------------------------------------------- Hit Testing

pub fn popover_hit_test(state: &DockState, kind: &PopoverKind, px: f32, py: f32) -> PopoverHit {
    let (w, h) = popover_size(kind);
    if !matches!(kind, PopoverKind::ControlPanel)
        && RectF::new(w - 36.0, 12.0, 24.0, 24.0).contains(px, py)
    {
        return PopoverHit::Close;
    }
    match kind {
        PopoverKind::Start => {
            let apps = filtered_start_apps(state);
            let cols = 3usize;
            let cw = (w - 32.0 - 16.0) / 3.0;
            let ch = 68.0;
            for (i, app) in apps.iter().enumerate() {
                let x = 16.0 + (i % cols) as f32 * (cw + 8.0);
                let y = 58.0 + (i / cols) as f32 * (ch + 8.0);
                if RectF::new(x, y, cw, ch).contains(px, py) {
                    return PopoverHit::StartLaunch(app.path.clone());
                }
            }
            let py0 = h - 40.0;
            let bw = (w - 32.0 - 16.0) / 3.0;
            for idx in 0..3u8 {
                if RectF::new(16.0 + idx as f32 * (bw + 8.0), py0, bw, 28.0).contains(px, py) {
                    return PopoverHit::StartPower(idx);
                }
            }
        }
        PopoverKind::Wifi => {
            if RectF::new(92.0, 13.0, 52.0, 22.0).contains(px, py) {
                return PopoverHit::WifiToggleRadio;
            }
            if RectF::new(w - 110.0, 13.0, 68.0, 22.0).contains(px, py) {
                return PopoverHit::WifiScan;
            }
            if RectF::new(w - 126.0, h - 32.0, 112.0, 22.0).contains(px, py) {
                return PopoverHit::WifiOpenAdvanced;
            }
            let mut y = 50.0;
            for net in state.wifi_networks.iter().take(6) {
                let row = RectF::new(14.0, y, w - 28.0, 36.0);
                if row.contains(px, py) {
                    return if net.connected {
                        PopoverHit::WifiDisconnect
                    } else {
                        PopoverHit::WifiConnect(net.ssid.clone())
                    };
                }
                y += 40.0;
            }
        }
        PopoverKind::Bluetooth => {
            if RectF::new(108.0, 13.0, 52.0, 22.0).contains(px, py) {
                return PopoverHit::BtToggleRadio;
            }
            if RectF::new(w - 110.0, 13.0, 68.0, 22.0).contains(px, py) {
                return PopoverHit::BtScan;
            }
            if RectF::new(w - 126.0, h - 32.0, 112.0, 22.0).contains(px, py) {
                return PopoverHit::BtOpenAdvanced;
            }
            let mut y = 50.0;
            for dev in state.bt_devices.iter().take(6) {
                let row = RectF::new(14.0, y, w - 28.0, 36.0);
                if row.contains(px, py) {
                    return PopoverHit::BtToggleDevice {
                        address: dev.address,
                        connect: !dev.connected,
                    };
                }
                y += 40.0;
            }
        }
        PopoverKind::TrayOverflow => {
            if RectF::new(w - 104.0, 13.0, 60.0, 22.0).contains(px, py) {
                return PopoverHit::TrayRefresh;
            }
            if RectF::new(w - 134.0, h - 32.0, 120.0, 22.0).contains(px, py) {
                return PopoverHit::TrayOpenSettings;
            }
            let cols = 3usize;
            let cw = (w - 28.0 - 16.0) / 3.0;
            let ch = 64.0;
            for i in 0..state.tray_apps.len().min(9) {
                let x = 14.0 + (i % cols) as f32 * (cw + 8.0);
                let y = 48.0 + (i / cols) as f32 * (ch + 8.0);
                if RectF::new(x, y, cw, ch).contains(px, py) {
                    return PopoverHit::TrayFocusApp(i);
                }
            }
        }
        PopoverKind::Clipboard => {
            if RectF::new(w - 108.0, 13.0, 64.0, 22.0).contains(px, py) {
                return PopoverHit::ClipboardClearAll;
            }
            let mut y = 48.0;
            for i in 0..state.clipboard_history.len().min(7) {
                if RectF::new(14.0, y, w - 28.0, 36.0).contains(px, py) {
                    return PopoverHit::ClipboardCopy(i);
                }
                y += 40.0;
            }
        }
        PopoverKind::QuickNote => {
            if RectF::new(w - 92.0, h - 38.0, 78.0, 26.0).contains(px, py) {
                return PopoverHit::QuickNoteSave;
            }
        }
        PopoverKind::AudioOutput => {
            if RectF::new(w - 126.0, h - 32.0, 112.0, 22.0).contains(px, py) {
                return PopoverHit::AudioOpenAdvanced;
            }
            let mut y = 48.0;
            for dev in state.audio_devices.iter().take(5) {
                let row = RectF::new(14.0, y, w - 28.0, 36.0);
                if row.contains(px, py) {
                    return PopoverHit::AudioSelectOutput(dev.id.clone());
                }
                y += 40.0;
            }
        }
        PopoverKind::ControlPanel => {
            if RectF::new(12.0, 12.0, 54.0, 66.0).contains(px, py) {
                return PopoverHit::WifiToggleRadio;
            }
            if RectF::new(66.0, 12.0, 100.0, 66.0).contains(px, py) {
                return PopoverHit::CpOpenWifi;
            }
            if RectF::new(12.0, 90.0, 66.0, 66.0).contains(px, py) {
                return PopoverHit::CpOpenBluetooth;
            }
            if RectF::new(100.0, 90.0, 66.0, 66.0).contains(px, py) {
                return PopoverHit::CpOpenWifi;
            }
            if RectF::new(186.0, 114.0, 44.0, 40.0).contains(px, py) {
                return PopoverHit::CpMediaPrev;
            }
            if RectF::new(233.0, 114.0, 44.0, 40.0).contains(px, py) {
                return PopoverHit::CpMediaPlayPause;
            }
            if RectF::new(280.0, 114.0, 44.0, 40.0).contains(px, py) {
                return PopoverHit::CpMediaNext;
            }
            if RectF::new(12.0, 168.0, 154.0, 66.0).contains(px, py) {
                return PopoverHit::CpToggleZen;
            }
            if RectF::new(178.0, 168.0, 66.0, 66.0).contains(px, py) {
                return PopoverHit::CpToggleAutoHide;
            }
            if RectF::new(266.0, 168.0, 66.0, 66.0).contains(px, py) {
                return PopoverHit::CpOpenCustomizer;
            }
            let br_bar = RectF::new(50.0, 272.0, 244.0, 36.0);
            if br_bar.contains(px, py) {
                let pct = (((px - br_bar.x) / br_bar.w).clamp(0.0, 1.0) * 100.0).round() as u8;
                return PopoverHit::CpBrightness(pct);
            }
            if RectF::new(14.0, 348.0, 36.0, 36.0).contains(px, py) {
                return PopoverHit::CpToggleMute;
            }
            if RectF::new(292.0, 346.0, 38.0, 38.0).contains(px, py) {
                return PopoverHit::CpOpenAudio;
            }
            let vol_bar = RectF::new(50.0, 350.0, 216.0, 36.0);
            if vol_bar.contains(px, py) {
                let pct = (((px - vol_bar.x) / vol_bar.w).clamp(0.0, 1.0) * 100.0).round() as u8;
                return PopoverHit::CpVolume(pct);
            }
            if RectF::new(12.0, 402.0, 154.0, 62.0).contains(px, py) {
                return PopoverHit::CpCycleTheme;
            }
            if RectF::new(178.0, 402.0, 154.0, 62.0).contains(px, py) {
                return PopoverHit::CpOpenSettings;
            }
            let circ_y = 476.0;
            let circ_d = 64.0;
            let circ_gap = 21.33;
            for i in 0..4usize {
                let cx_x = 12.0 + i as f32 * (circ_d + circ_gap);
                if RectF::new(cx_x, circ_y, circ_d, circ_d).contains(px, py) {
                    return match i {
                        0 => PopoverHit::CpTogglePomodoro,
                        1 => PopoverHit::CpLaunchCalc,
                        2 => PopoverHit::CpLockPc,
                        _ => PopoverHit::CpScreenshot,
                    };
                }
            }
        }
        PopoverKind::Weather => {
            if RectF::new(w - 36.0 - 64.0, 13.0, 58.0, 22.0).contains(px, py) {
                return PopoverHit::ChangeCity;
            }
            if RectF::new(12.0, 116.0, w - 24.0, 70.0).contains(px, py) {
                return PopoverHit::Refresh;
            }
        }
        PopoverKind::Calendar { .. } => {
            if RectF::new(196.0, 14.0, 24.0, 24.0).contains(px, py) {
                return PopoverHit::CalendarPrevMonth;
            }
            if RectF::new(224.0, 14.0, 52.0, 24.0).contains(px, py) {
                return PopoverHit::CalendarToday;
            }
            if RectF::new(280.0, 14.0, 24.0, 24.0).contains(px, py) {
                return PopoverHit::CalendarNextMonth;
            }
            if calendar_add_rect(w, h).contains(px, py) {
                return PopoverHit::CalendarAddEvent;
            }
            if calendar_input_rect(w, h).contains(px, py) {
                return PopoverHit::CalendarInputFocus;
            }
            for (row, (idx, _)) in todays_events(state).iter().take(CAL_MAX_ROWS).enumerate() {
                let y = CAL_ROWS_Y + row as f32 * CAL_ROW_H;
                if RectF::new(w - 42.0, y + 2.0, 28.0, 30.0).contains(px, py) {
                    return PopoverHit::CalendarDeleteEvent(*idx);
                }
            }
        }
        _ => {}
    }
    PopoverHit::None
}
