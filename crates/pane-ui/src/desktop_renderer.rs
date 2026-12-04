use chrono::{Datelike, Local, NaiveDate, Timelike};
use pane_core::{
    ClockStyle, ColorRgba, DesktopWidgetItem, DesktopWidgetKind, DesktopWidgetStyle,
    DesktopWidgetsConfig, DockState, RectF, ThemeTokens,
};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopHit {
    None,
    WidgetBody(usize),
    CalendarPrev(usize),
    CalendarNext(usize),
    MediaPrev(usize),
    MediaPlayPause(usize),
    MediaNext(usize),
    StickyInput(usize),
    StickyTodo(usize, usize),
}

pub fn render_desktop_layer(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    cfg: &DesktopWidgetsConfig,
    cal_year: i32,
    cal_month: u32,
    sticky_focused: bool,
    dragging_idx: Option<usize>,
) {
    let tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    unsafe {
        surface.d2d_ctx.BeginDraw();
        surface.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));

        if !cfg.zen_mode {
            let p = WidgetPainter {
                ctx: &surface.d2d_ctx,
                dwrite: &gpu.dwrite_factory,
                tokens: &tokens,
            };

            for (idx, item) in cfg.widgets.iter().enumerate() {
                if !item.enabled {
                    continue;
                }
                let s = item.scale.factor();
                let (bw, bh) = item.kind.base_size();
                surface.d2d_ctx.SetTransform(&Matrix3x2 {
                    M11: s,
                    M12: 0.0,
                    M21: 0.0,
                    M22: s,
                    M31: item.x,
                    M32: item.y,
                });

                let r = RectF::new(0.0, 0.0, bw, bh);
                let (fg, muted) = draw_widget_chrome(&p, r, item, dragging_idx == Some(idx));

                match item.kind {
                    DesktopWidgetKind::GiantClock => draw_giant_clock(&p, r, item.clock_style, fg, muted),
                    DesktopWidgetKind::MonthlyCalendar => {
                        draw_monthly_calendar(&p, r, cal_year, cal_month, fg, muted)
                    }
                    DesktopWidgetKind::WeatherCard => draw_weather_card(&p, r, state, fg, muted),
                    DesktopWidgetKind::SystemTelemetry => draw_telemetry_card(&p, r, state, fg, muted),
                    DesktopWidgetKind::NowPlayingVinyl => draw_vinyl_card(&p, r, state, fg, muted),
                    DesktopWidgetKind::StickyNotes => {
                        draw_sticky_card(&p, r, state, &cfg.sticky_text, sticky_focused, fg, muted)
                    }
                }

                if item.locked {
                    p.draw_text_regular("\u{1F512}", RectF::new(r.right() - 22.0, 6.0, 16.0, 16.0), 9.0, 0, muted);
                }
            }
            surface.d2d_ctx.SetTransform(&Matrix3x2::identity());
        }

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

fn draw_widget_chrome(
    p: &WidgetPainter<'_>,
    r: RectF,
    item: &DesktopWidgetItem,
    is_dragging: bool,
) -> (ColorRgba, ColorRgba) {
    let op = item.opacity.clamp(0.18, 0.90);
    match item.style {
        DesktopWidgetStyle::FrostedDark => {
            p.fill_rounded_rect_vgrad(
                r,
                18.0,
                ColorRgba::new(0.10, 0.12, 0.16, op),
                ColorRgba::new(0.04, 0.05, 0.08, (op + 0.14).min(0.92)),
            );
            p.stroke_rounded_rect_vgrad(
                RectF::new(0.5, 0.5, r.w - 1.0, r.h - 1.0),
                18.0,
                ColorRgba::new(1.0, 1.0, 1.0, if is_dragging { 0.45 } else { 0.16 }),
                ColorRgba::new(1.0, 1.0, 1.0, 0.04),
                if is_dragging { 1.4 } else { 0.85 },
            );
            (ColorRgba::hex_rgb(0xFFFFFF, 0.96), ColorRgba::hex_rgb(0xCBD5E1, 0.78))
        }
        DesktopWidgetStyle::FrostedLight => {
            p.fill_rounded_rect_vgrad(
                r,
                18.0,
                ColorRgba::new(0.96, 0.97, 0.99, (op + 0.22).min(0.88)),
                ColorRgba::new(0.88, 0.91, 0.95, (op + 0.28).min(0.92)),
            );
            p.stroke_rounded_rect_vgrad(
                RectF::new(0.5, 0.5, r.w - 1.0, r.h - 1.0),
                18.0,
                ColorRgba::new(1.0, 1.0, 1.0, 0.72),
                ColorRgba::new(0.0, 0.0, 0.0, 0.10),
                0.85,
            );
            (ColorRgba::hex_rgb(0x0F172A, 0.95), ColorRgba::hex_rgb(0x475569, 0.82))
        }
        DesktopWidgetStyle::MinimalistTypographic => {
            if is_dragging {
                p.stroke_rounded_rect(r, 14.0, ColorRgba::new(1.0, 1.0, 1.0, 0.30), 1.0);
            }
            (ColorRgba::hex_rgb(0xFFFFFF, 0.97), ColorRgba::new(1.0, 1.0, 1.0, 0.76))
        }
    }
}

fn draw_giant_clock(p: &WidgetPainter<'_>, r: RectF, style: ClockStyle, fg: ColorRgba, muted: ColorRgba) {
    let now = Local::now();
    let hr = now.hour();
    let greeting = match hr {
        5..=11 => "GOOD MORNING",
        12..=17 => "GOOD AFTERNOON",
        18..=21 => "GOOD EVENING",
        _ => "GOOD NIGHT",
    };
    let shadow = ColorRgba::new(0.0, 0.0, 0.0, 0.35);

    match style {
        ClockStyle::StackedBold => {
            let time = now.format("%H:%M").to_string();
            let date = now.format("%A, %d %B %Y").to_string();
            p.draw_text(greeting, RectF::new(18.0, 12.0, r.w - 36.0, 18.0), 10.5, true, -1, muted);
            p.draw_text(&time, RectF::new(19.0, 32.0, r.w - 32.0, 74.0), 62.0, true, -1, shadow);
            p.draw_text(&time, RectF::new(17.0, 30.0, r.w - 32.0, 74.0), 62.0, true, -1, fg);
            p.draw_text_regular(&date, RectF::new(18.0, 108.0, r.w - 36.0, 24.0), 13.5, -1, muted);
        }
        ClockStyle::SplitModern => {
            let day = now.format("%A").to_string().to_uppercase();
            let time = now.format("%H:%M:%S").to_string();
            let date = now.format("%d %b %Y").to_string();
            p.draw_text(&day, RectF::new(16.0, 16.0, r.w - 32.0, 30.0), 22.0, true, 0, fg);
            p.draw_text(&time, RectF::new(16.0, 52.0, r.w - 32.0, 46.0), 34.0, true, 0, ColorRgba::hex_rgb(0x60A5FA, 0.98));
            p.draw_text_regular(&format!("{greeting}  \u{00B7}  {date}"), RectF::new(16.0, 106.0, r.w - 32.0, 22.0), 11.0, 0, muted);
        }
        ClockStyle::AnalogGlass => {
            let cx = 76.0;
            let cy = r.h * 0.5;
            let rad = 52.0;
            p.fill_circle(cx, cy, rad, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
            p.stroke_circle(cx, cy, rad, ColorRgba::new(1.0, 1.0, 1.0, 0.28), 1.4);
            let s = now.second() as f32;
            let m = now.minute() as f32 + s / 60.0;
            let h = (hr % 12) as f32 + m / 60.0;
            let ha = (h / 12.0) * std::f32::consts::TAU;
            let ma = (m / 60.0) * std::f32::consts::TAU;
            let sa = (s / 60.0) * std::f32::consts::TAU;
            p.draw_line(cx, cy, cx + ha.sin() * 26.0, cy - ha.cos() * 26.0, fg, 3.0);
            p.draw_line(cx, cy, cx + ma.sin() * 38.0, cy - ma.cos() * 38.0, fg, 2.0);
            p.draw_line(cx, cy, cx + sa.sin() * 42.0, cy - sa.cos() * 42.0, ColorRgba::hex_rgb(0xFF9F0A, 1.0), 1.2);
            p.fill_circle(cx, cy, 3.0, fg);

            p.draw_text(greeting, RectF::new(146.0, 32.0, r.w - 160.0, 18.0), 10.0, true, -1, muted);
            p.draw_text(&now.format("%H:%M").to_string(), RectF::new(146.0, 52.0, r.w - 160.0, 38.0), 30.0, true, -1, fg);
            p.draw_text_regular(&now.format("%a, %d %b").to_string(), RectF::new(146.0, 94.0, r.w - 160.0, 22.0), 12.5, -1, muted);
        }
    }
}

fn draw_monthly_calendar(p: &WidgetPainter<'_>, r: RectF, year: i32, month: u32, fg: ColorRgba, muted: ColorRgba) {
    let today = Local::now().date_naive();
    let mname = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ][(month.clamp(1, 12) - 1) as usize];

    p.draw_text(&format!("{mname} {year}"), RectF::new(16.0, 12.0, 160.0, 24.0), 14.0, true, -1, fg);
    let prev_r = RectF::new(r.w - 64.0, 12.0, 22.0, 22.0);
    let next_r = RectF::new(r.w - 36.0, 12.0, 22.0, 22.0);
    p.fill_rounded_rect(prev_r, 6.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
    p.fill_rounded_rect(next_r, 6.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
    p.draw_text("\u{2039}", prev_r, 12.0, true, 0, fg);
    p.draw_text("\u{203A}", next_r, 12.0, true, 0, fg);

    let cw = (r.w - 24.0) / 7.0;
    let ch = 28.0;
    for (i, d) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        let col = if i >= 5 { ColorRgba::hex_rgb(0xFF6B6B, 0.90) } else { muted };
        p.draw_text(d, RectF::new(12.0 + i as f32 * cw, 42.0, cw, 16.0), 9.5, true, 0, col);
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
            let col_i = slot % 7;
            let row_i = slot / 7;
            let cx = 12.0 + col_i as f32 * cw;
            let cy = 62.0 + row_i as f32 * ch;
            let is_today = today.year() == year && today.month() == month && today.day() == day;
            if is_today {
                p.fill_circle(cx + cw * 0.5, cy + ch * 0.5, 11.5, ColorRgba::hex_rgb(0x0A84FF, 1.0));
            }
            let txt_col = if is_today {
                ColorRgba::hex_rgb(0xFFFFFF, 1.0)
            } else if col_i >= 5 {
                ColorRgba::hex_rgb(0xFF8A80, 0.92)
            } else {
                fg
            };
            p.draw_text(&format!("{day}"), RectF::new(cx, cy, cw, ch), 11.0, is_today, 0, txt_col);
        }
    }
}

fn draw_weather_card(p: &WidgetPainter<'_>, r: RectF, state: &DockState, fg: ColorRgba, muted: ColorRgba) {
    let wx = &state.weather;
    p.draw_text(&state.config.weather_city, RectF::new(16.0, 12.0, 160.0, 20.0), 13.5, true, -1, fg);
    p.draw_text(&format!("{:.0}\u{00B0}", wx.temp_c), RectF::new(16.0, 34.0, 92.0, 44.0), 36.0, true, -1, fg);
    p.draw_weather_icon(r.w - 42.0, 50.0, 38.0, &wx.condition);
    p.draw_text_regular(
        &format!("{}  \u{00B7}  Humidity {}%", wx.condition, wx.humidity_percent),
        RectF::new(16.0, 78.0, r.w - 32.0, 16.0),
        10.5,
        -1,
        muted,
    );

    // 3-Day Forecast strip
    let y0 = 102.0;
    let cw = (r.w - 28.0) / 3.0;
    for (i, d) in wx.daily.iter().take(3).enumerate() {
        let bx = 14.0 + i as f32 * cw;
        p.fill_rounded_rect(RectF::new(bx + 2.0, y0, cw - 4.0, 52.0), 10.0, ColorRgba::new(1.0, 1.0, 1.0, 0.07));
        p.draw_text(&d.day_label, RectF::new(bx, y0 + 4.0, cw, 15.0), 10.0, true, 0, muted);
        p.draw_text(
            &format!("{:.0}\u{00B0}/{:.0}\u{00B0}", d.max_c, d.min_c),
            RectF::new(bx, y0 + 24.0, cw, 20.0),
            11.0,
            true,
            0,
            fg,
        );
    }
}

fn draw_telemetry_card(p: &WidgetPainter<'_>, r: RectF, state: &DockState, fg: ColorRgba, muted: ColorRgba) {
    let sys = &state.system;
    p.draw_text("System Telemetry", RectF::new(16.0, 12.0, 180.0, 20.0), 12.5, true, -1, fg);

    let disk_r = if sys.disk_total_gb > 0.1 { sys.disk_used_gb / sys.disk_total_gb } else { 0.0 };
    let rows = [
        ("CPU", format!("{}%", sys.cpu_percent), sys.cpu_percent as f32 / 100.0, 0x0A84FFu32),
        ("RAM", format!("{:.1}/{:.0}G", sys.ram_used_gb, sys.ram_total_gb), sys.ram_percent as f32 / 100.0, 0x30D158),
        ("Disk C:", format!("{:.0}/{:.0}G", sys.disk_used_gb, sys.disk_total_gb), disk_r, 0x64D2FF),
        ("Net", format!("\u{2193}{:.0} \u{2191}{:.0} KB/s", sys.net_down_kbps, sys.net_up_kbps), ((sys.net_down_kbps + sys.net_up_kbps) / 5000.0).clamp(0.03, 1.0), 0xBF5AF2),
    ];

    let mut y = 38.0;
    for (lbl, val, ratio, hex) in rows {
        p.draw_text(lbl, RectF::new(16.0, y, 64.0, 15.0), 10.5, true, -1, muted);
        p.draw_text(&val, RectF::new(80.0, y, r.w - 96.0, 15.0), 10.5, true, 1, fg);
        let bar = RectF::new(16.0, y + 17.0, r.w - 32.0, 4.5);
        p.fill_rounded_rect(bar, 2.25, ColorRgba::new(1.0, 1.0, 1.0, 0.14));
        p.fill_rounded_rect(
            RectF::new(bar.x, bar.y, (bar.w * ratio.clamp(0.02, 1.0)).max(5.0), bar.h),
            2.25,
            ColorRgba::hex_rgb(hex, 1.0),
        );
        y += 28.0;
    }

    // Mini CPU Sparkline at bottom
    if sys.cpu_history.len() >= 2 {
        let gx = 16.0;
        let gw = r.w - 32.0;
        let gy = 152.0;
        let gh = 22.0;
        let step = gw / (sys.cpu_history.len() - 1) as f32;
        for i in 0..sys.cpu_history.len() - 1 {
            let x1 = gx + i as f32 * step;
            let y1 = gy + gh * (1.0 - sys.cpu_history[i].clamp(0.0, 1.0));
            let x2 = gx + (i + 1) as f32 * step;
            let y2 = gy + gh * (1.0 - sys.cpu_history[i + 1].clamp(0.0, 1.0));
            p.draw_line(x1, y1, x2, y2, ColorRgba::hex_rgb(0x0A84FF, 0.9), 1.5);
        }
    }
}

fn draw_vinyl_card(p: &WidgetPainter<'_>, r: RectF, state: &DockState, fg: ColorRgba, muted: ColorRgba) {
    // Vinyl disc + Album cover
    let cx = 48.0;
    let cy = r.h * 0.5;
    p.fill_circle(cx, cy, 34.0, ColorRgba::new(0.05, 0.05, 0.06, 0.95));
    p.stroke_circle(cx, cy, 31.0, ColorRgba::new(1.0, 1.0, 1.0, 0.10), 1.0);
    if let Some(cov) = &state.media.cover {
        p.draw_bitmap_rgba(RectF::new(cx - 22.0, cy - 22.0, 44.0, 44.0), cov, 1.0);
    } else {
        p.fill_circle(cx, cy, 20.0, ColorRgba::hex_rgb(0xD97757, 0.85));
    }
    p.fill_circle(cx, cy, 5.0, ColorRgba::new(0.06, 0.07, 0.09, 0.95));

    let title = if state.media.title.is_empty() { "Nothing Playing" } else { &state.media.title };
    let artist = if state.media.artist.is_empty() { "Windows SMTC" } else { &state.media.artist };
    p.draw_text(title, RectF::new(92.0, 14.0, r.w - 106.0, 20.0), 12.5, true, -1, fg);
    p.draw_text_regular(artist, RectF::new(92.0, 34.0, r.w - 106.0, 16.0), 10.5, -1, muted);

    // Animated visualizer bars
    for i in 0..8 {
        let h = if state.media.playing {
            (state.animations.eq_phase + i as f32 * 1.1).sin().abs() * 14.0 + 3.0
        } else {
            3.0
        };
        let bx = 94.0 + i as f32 * 6.5;
        p.fill_rounded_rect(
            RectF::new(bx, 62.0 - h * 0.5, 3.0, h),
            1.5,
            ColorRgba::hex_rgb(0x30D158, 0.90),
        );
    }

    // Playback transport buttons
    let (pr, pl, nx) = vinyl_media_rects(r);
    for rc in [pr, pl, nx] {
        p.fill_circle(rc.x + rc.w * 0.5, rc.y + rc.h * 0.5, 13.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
    }
    p.draw_media_glyph(0, pr.x + pr.w * 0.5, pr.y + pr.h * 0.5, fg);
    p.draw_media_glyph(if state.media.playing { 2 } else { 1 }, pl.x + pl.w * 0.5, pl.y + pl.h * 0.5, fg);
    p.draw_media_glyph(3, nx.x + nx.w * 0.5, nx.y + nx.h * 0.5, fg);
}

fn vinyl_media_rects(r: RectF) -> (RectF, RectF, RectF) {
    let y = r.h - 36.0;
    (
        RectF::new(r.w - 110.0, y, 28.0, 26.0),
        RectF::new(r.w - 76.0, y, 28.0, 26.0),
        RectF::new(r.w - 42.0, y, 28.0, 26.0),
    )
}

fn draw_sticky_card(
    p: &WidgetPainter<'_>,
    r: RectF,
    state: &DockState,
    sticky_text: &str,
    focused: bool,
    fg: ColorRgba,
    muted: ColorRgba,
) {
    p.draw_text("Quick Notes & To-Do", RectF::new(16.0, 12.0, r.w - 32.0, 20.0), 12.5, true, -1, ColorRgba::hex_rgb(0xFFD60A, 0.96));

    // Direct-type sticky note box
    let note_r = RectF::new(14.0, 38.0, r.w - 28.0, 56.0);
    p.fill_rounded_rect(note_r, 10.0, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
    if focused {
        p.stroke_rounded_rect(note_r, 10.0, ColorRgba::hex_rgb(0xFFD60A, 0.85), 1.2);
    }
    let shown = if focused {
        format!("{sticky_text}|")
    } else {
        sticky_text.to_string()
    };
    p.draw_text_regular(&shown, RectF::new(note_r.x + 8.0, note_r.y + 4.0, note_r.w - 16.0, note_r.h - 8.0), 11.0, -1, fg);

    // Interactive checklist items
    let mut y = 104.0;
    for t in state.config.todos.iter().take(4) {
        let mark = if t.done { "\u{25CF}" } else { "\u{25CB}" };
        let col = if t.done { muted } else { fg };
        p.draw_text_regular(&format!("{mark}  {}", t.text), RectF::new(16.0, y, r.w - 32.0, 22.0), 11.5, -1, col);
        y += 24.0;
    }
}

pub fn desktop_hit_test(cfg: &DesktopWidgetsConfig, px: f32, py: f32) -> DesktopHit {
    if cfg.zen_mode {
        return DesktopHit::None;
    }
    for (idx, item) in cfg.widgets.iter().enumerate().rev() {
        if !item.enabled {
            continue;
        }
        let s = item.scale.factor();
        let (bw, bh) = item.kind.base_size();
        let lx = (px - item.x) / s;
        let ly = (py - item.y) / s;
        if lx < 0.0 || ly < 0.0 || lx > bw || ly > bh {
            continue;
        }
        let r = RectF::new(0.0, 0.0, bw, bh);
        match item.kind {
            DesktopWidgetKind::MonthlyCalendar => {
                if RectF::new(r.w - 64.0, 12.0, 22.0, 22.0).contains(lx, ly) {
                    return DesktopHit::CalendarPrev(idx);
                }
                if RectF::new(r.w - 36.0, 12.0, 22.0, 22.0).contains(lx, ly) {
                    return DesktopHit::CalendarNext(idx);
                }
            }
            DesktopWidgetKind::NowPlayingVinyl => {
                let (pr, pl, nx) = vinyl_media_rects(r);
                if pr.contains(lx, ly) {
                    return DesktopHit::MediaPrev(idx);
                }
                if pl.contains(lx, ly) {
                    return DesktopHit::MediaPlayPause(idx);
                }
                if nx.contains(lx, ly) {
                    return DesktopHit::MediaNext(idx);
                }
            }
            DesktopWidgetKind::StickyNotes => {
                if RectF::new(14.0, 38.0, r.w - 28.0, 56.0).contains(lx, ly) {
                    return DesktopHit::StickyInput(idx);
                }
                for ti in 0..4 {
                    let y = 104.0 + ti as f32 * 24.0;
                    if RectF::new(14.0, y, r.w - 28.0, 22.0).contains(lx, ly) {
                        return DesktopHit::StickyTodo(idx, ti);
                    }
                }
            }
            _ => {}
        }
        return DesktopHit::WidgetBody(idx);
    }
    DesktopHit::None
}
