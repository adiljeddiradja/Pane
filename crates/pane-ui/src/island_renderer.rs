use std::path::Path;

use chrono::Local;
use pane_core::{ColorRgba, DockState, RectF, ThemeTokens};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use pane_widgets::{ProductivityTimers, WidgetEngine};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const ISLAND_WIN_W: f32 = 396.0;
pub const ISLAND_WIN_H: f32 = 122.0;

pub const ISLAND_IDLE_W: f32 = 180.0;
pub const ISLAND_IDLE_H: f32 = 32.0;
pub const ISLAND_EXP_W: f32 = 380.0;
pub const ISLAND_EXP_H: f32 = 110.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandHit {
    None,
    Body,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    OpenClipboard,
    ShelfFile(usize),
    TrashShelf,
    ClearShelf,
}

pub fn island_capsule_rect(expand: f32) -> (RectF, f32) {
    let t = expand.clamp(0.0, 1.0);
    let w = ISLAND_IDLE_W + (ISLAND_EXP_W - ISLAND_IDLE_W) * t;
    let h = ISLAND_IDLE_H + (ISLAND_EXP_H - ISLAND_IDLE_H) * t;
    let r = 16.0 + (24.0 - 16.0) * t;
    let x = (ISLAND_WIN_W - w) * 0.5;
    let y = 4.0;
    (RectF::new(x, y, w, h), r)
}

pub fn render_island(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    engine: &WidgetEngine,
) {
    let tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    let expand = state.animations.island_expand.value.clamp(0.0, 1.0);
    let (cap, radius) = island_capsule_rect(expand);
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::new(1.0, 1.0, 1.0, 0.65);

    unsafe {
        surface.d2d_ctx.BeginDraw();
        surface.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));

        let p = WidgetPainter {
            ctx: &surface.d2d_ctx,
            dwrite: &gpu.dwrite_factory,
            tokens: &tokens,
        };

        let border_col = if state.config.adaptive_wallpaper_tint {
            state
                .wallpaper_accent
                .map(|c| c.with_alpha(0.45))
                .unwrap_or(ColorRgba::new(1.0, 1.0, 1.0, 0.14))
        } else {
            ColorRgba::new(1.0, 1.0, 1.0, 0.14)
        };
        p.fill_rounded_rect(cap, radius, ColorRgba::new(0.03, 0.035, 0.045, 0.94));
        p.stroke_rounded_rect(
            RectF::new(cap.x + 0.5, cap.y + 0.5, cap.w - 1.0, cap.h - 1.0),
            radius,
            border_col,
            1.0,
        );

        if expand < 0.35 {
            // --- IDLE STATE (180x32) ---
            let alpha = (1.0 - expand / 0.35).clamp(0.0, 1.0);
            let now = Local::now();
            if state.media.playing {
                // Mini album dot + animated 5-bar waveform visualizer
                let tint = state
                    .media
                    .tint
                    .map(|c| ColorRgba::new(c[0], c[1], c[2], alpha))
                    .unwrap_or(ColorRgba::hex_rgb(0x30D158, alpha));
                p.fill_circle(cap.x + 18.0, cap.y + cap.h * 0.5, 6.0, tint);
                let title = if state.media.title.is_empty() {
                    "Playing"
                } else {
                    &state.media.title
                };
                p.draw_text(
                    title,
                    RectF::new(cap.x + 30.0, cap.y, cap.w - 76.0, cap.h),
                    11.0,
                    true,
                    -1,
                    white.with_alpha(alpha),
                );
                draw_visualizer(&p, cap.right() - 40.0, cap.y + cap.h * 0.5, 5, 11.0, state.animations.eq_phase, ColorRgba::hex_rgb(0x30D158, alpha));
            } else {
                // Compact clock + battery / charging glow pill
                let charge_col = if state.system.battery_charging {
                    ColorRgba::hex_rgb(0x30D158, alpha)
                } else {
                    ColorRgba::hex_rgb(0x0A84FF, alpha)
                };
                p.fill_circle(cap.x + 16.0, cap.y + cap.h * 0.5, 3.8, charge_col);
                p.draw_text(
                    &now.format("%H:%M").to_string(),
                    RectF::new(cap.x + 26.0, cap.y, 64.0, cap.h),
                    12.0,
                    true,
                    -1,
                    white.with_alpha(alpha),
                );
                let right_txt = if engine.timers.pomo_running {
                    ProductivityTimers::format_mm_ss(engine.timers.pomo_remaining_secs)
                } else if !state.file_shelf.is_empty() {
                    format!("{} file(s)", state.file_shelf.len())
                } else {
                    format!("{}%", state.system.battery_percent)
                };
                p.draw_text_regular(
                    &right_txt,
                    RectF::new(cap.right() - 68.0, cap.y, 56.0, cap.h),
                    11.0,
                    1,
                    if state.system.battery_charging {
                        ColorRgba::hex_rgb(0x30D158, alpha)
                    } else {
                        muted.with_alpha(alpha)
                    },
                );
            }
        } else {
            // --- EXPANDED STATE (380x110) ---
            let alpha = ((expand - 0.35) / 0.65).clamp(0.0, 1.0);
            let w_a = white.with_alpha(alpha);
            let m_a = muted.with_alpha(alpha);

            // Album cover mini (48x48)
            let cov_r = RectF::new(cap.x + 14.0, cap.y + 14.0, 48.0, 48.0);
            if let Some(cov) = &state.media.cover {
                p.draw_bitmap_rgba(cov_r, cov, alpha);
                p.stroke_rounded_rect(cov_r, 10.0, ColorRgba::new(1.0, 1.0, 1.0, 0.16 * alpha), 1.0);
            } else {
                let tint = state
                    .media
                    .tint
                    .map(|c| ColorRgba::new(c[0], c[1], c[2], 0.85 * alpha))
                    .unwrap_or(ColorRgba::new(0.14, 0.16, 0.22, 0.9 * alpha));
                p.fill_rounded_rect(cov_r, 12.0, tint);
                p.draw_media_glyph(1, cov_r.x + 24.0, cov_r.y + 24.0, w_a);
            }

            // Title & artist + live waveform visualizer
            let title = if state.media.title.is_empty() {
                "No Media Playing"
            } else {
                &state.media.title
            };
            let artist = if state.media.artist.is_empty() {
                "Drop files here for Quick Shelf"
            } else {
                &state.media.artist
            };
            p.draw_text(title, RectF::new(cap.x + 72.0, cap.y + 12.0, cap.w - 150.0, 18.0), 12.5, true, -1, w_a);
            p.draw_text_regular(artist, RectF::new(cap.x + 72.0, cap.y + 30.0, cap.w - 150.0, 16.0), 10.5, -1, m_a);
            draw_visualizer(
                &p,
                cap.right() - 56.0,
                cap.y + 28.0,
                7,
                16.0,
                if state.media.playing { state.animations.eq_phase } else { 0.0 },
                if state.media.playing {
                    ColorRgba::hex_rgb(0x30D158, alpha)
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.25 * alpha)
                },
            );

            // Duration progress bar + transport buttons
            let prog_r = RectF::new(cap.x + 72.0, cap.y + 54.0, cap.w - 184.0, 4.0);
            p.fill_rounded_rect(prog_r, 2.0, ColorRgba::new(1.0, 1.0, 1.0, 0.16 * alpha));
            let frac = if state.media.duration_secs > 1.0 {
                (state.media.position_secs / state.media.duration_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if frac > 0.01 {
                p.fill_rounded_rect(
                    RectF::new(prog_r.x, prog_r.y, (prog_r.w * frac).max(4.0), prog_r.h),
                    2.0,
                    w_a,
                );
            }

            let (prev_r, play_r, next_r) = island_media_rects(cap);
            p.draw_media_glyph(0, prev_r.x + prev_r.w * 0.5, prev_r.y + prev_r.h * 0.5, w_a);
            p.draw_media_glyph(
                if state.media.playing { 2 } else { 1 },
                play_r.x + play_r.w * 0.5,
                play_r.y + play_r.h * 0.5,
                w_a,
            );
            p.draw_media_glyph(3, next_r.x + next_r.w * 0.5, next_r.y + next_r.h * 0.5, w_a);

            // Bottom strip: Charging glow pill + Pomodoro + Quick File Shelf
            let strip_y = cap.y + 72.0;
            p.draw_line(
                cap.x + 14.0,
                strip_y - 4.0,
                cap.right() - 14.0,
                strip_y - 4.0,
                ColorRgba::new(1.0, 1.0, 1.0, 0.10 * alpha),
                1.0,
            );

            // Charging glow badge
            let bat_r = RectF::new(cap.x + 14.0, strip_y + 2.0, 68.0, 24.0);
            let bat_col = if state.system.battery_charging {
                ColorRgba::hex_rgb(0x30D158, 0.24 * alpha)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.08 * alpha)
            };
            p.fill_rounded_rect(bat_r, 12.0, bat_col);
            p.draw_text(
                &format!(
                    "{}{}%",
                    if state.system.battery_charging { "\u{26A1}" } else { "" },
                    state.system.battery_percent
                ),
                bat_r,
                10.5,
                true,
                0,
                if state.system.battery_charging {
                    ColorRgba::hex_rgb(0x30D158, alpha)
                } else {
                    w_a
                },
            );

            // Active Pomodoro pill or File Shelf
            let mut sx = bat_r.right() + 8.0;
            if engine.timers.pomo_running {
                let pr = RectF::new(sx, strip_y + 2.0, 68.0, 24.0);
                p.fill_rounded_rect(pr, 12.0, ColorRgba::hex_rgb(0xFF453A, 0.25 * alpha));
                p.draw_text(
                    &ProductivityTimers::format_mm_ss(engine.timers.pomo_remaining_secs),
                    pr,
                    10.5,
                    true,
                    0,
                    ColorRgba::hex_rgb(0xFF453A, alpha),
                );
                sx = pr.right() + 8.0;
            }

            // Clipboard History quick pill with crisp iOS Clipboard icon
            let clip_r = RectF::new(sx, strip_y + 2.0, 50.0, 24.0);
            p.fill_rounded_rect(clip_r, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.10 * alpha));
            p.draw_ios_clipboard(clip_r.x + 12.0, clip_r.y + 12.0, 11.0, ColorRgba::hex_rgb(0x88E5FF, alpha));
            p.draw_text("Clip", RectF::new(clip_r.x + 19.0, clip_r.y, 28.0, clip_r.h), 9.5, true, -1, ColorRgba::hex_rgb(0x88E5FF, alpha));
            sx = clip_r.right() + 6.0;

            // Quick File Shelf (drag-and-drop files onto the Island!)
            let shelf_w = (cap.right() - 14.0) - sx;
            if state.file_shelf.is_empty() {
                let sr = RectF::new(sx, strip_y + 2.0, shelf_w, 24.0);
                p.fill_rounded_rect(sr, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.06 * alpha));
                p.draw_text_regular("Drop files here (Shelf)", sr, 9.8, 0, m_a);
            } else {
                let count = state.file_shelf.len().min(2);
                let item_w = ((shelf_w - 50.0) / count as f32).max(46.0);
                for (i, path) in state.file_shelf.iter().take(count).enumerate() {
                    let fr = RectF::new(sx + i as f32 * (item_w + 4.0), strip_y + 2.0, item_w, 24.0);
                    p.fill_rounded_rect(fr, 10.0, ColorRgba::hex_rgb(0x0A84FF, 0.28 * alpha));
                    let name = Path::new(path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("File");
                    p.draw_text(
                        name,
                        RectF::new(fr.x + 6.0, fr.y, fr.w - 12.0, fr.h),
                        9.5,
                        false,
                        0,
                        w_a,
                    );
                }
                let trash = RectF::new(cap.right() - 60.0, strip_y + 2.0, 22.0, 24.0);
                p.fill_rounded_rect(trash, 10.0, ColorRgba::hex_rgb(0xFF453A, 0.28 * alpha));
                p.draw_ios_trash(trash.x + 11.0, trash.y + 12.0, 11.0, ColorRgba::hex_rgb(0xFF8A80, alpha));

                let clr = RectF::new(cap.right() - 36.0, strip_y + 2.0, 22.0, 24.0);
                p.fill_rounded_rect(clr, 10.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12 * alpha));
                p.draw_ios_close(clr.x + 11.0, clr.y + 12.0, 3.8, w_a);
            }
        }

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

fn draw_visualizer(
    p: &WidgetPainter<'_>,
    x0: f32,
    cy: f32,
    bars: usize,
    max_h: f32,
    phase: f32,
    color: ColorRgba,
) {
    for i in 0..bars {
        let h = if phase > 0.001 {
            ((phase + i as f32 * 1.15).sin().abs() * 0.72 + 0.22) * max_h
        } else {
            3.0
        };
        let bx = x0 + i as f32 * 5.5;
        p.fill_rounded_rect(RectF::new(bx, cy - h * 0.5, 2.8, h), 1.4, color);
    }
}

fn island_media_rects(cap: RectF) -> (RectF, RectF, RectF) {
    let y = cap.y + 44.0;
    let x = cap.right() - 100.0;
    (
        RectF::new(x, y, 26.0, 24.0),
        RectF::new(x + 30.0, y, 26.0, 24.0),
        RectF::new(x + 60.0, y, 26.0, 24.0),
    )
}

pub fn island_hit_test(state: &DockState, px: f32, py: f32) -> IslandHit {
    let expand = state.animations.island_expand.value;
    let (cap, _) = island_capsule_rect(expand);
    if !cap.contains(px, py) {
        return IslandHit::None;
    }
    if expand >= 0.5 {
        let (prev_r, play_r, next_r) = island_media_rects(cap);
        if prev_r.contains(px, py) {
            return IslandHit::MediaPrev;
        }
        if play_r.contains(px, py) {
            return IslandHit::MediaPlayPause;
        }
        if next_r.contains(px, py) {
            return IslandHit::MediaNext;
        }
        let strip_y = cap.y + 72.0;
        let clip_x = cap.x + 90.0;
        if RectF::new(clip_x, strip_y + 2.0, 48.0, 24.0).contains(px, py) {
            return IslandHit::OpenClipboard;
        }
        if !state.file_shelf.is_empty() {
            if RectF::new(cap.right() - 60.0, strip_y + 2.0, 22.0, 24.0).contains(px, py) {
                return IslandHit::TrashShelf;
            }
            if RectF::new(cap.right() - 36.0, strip_y + 2.0, 22.0, 24.0).contains(px, py) {
                return IslandHit::ClearShelf;
            }
            let sx = clip_x + 54.0;
            let shelf_w = (cap.right() - 14.0) - sx;
            let count = state.file_shelf.len().min(2);
            let item_w = ((shelf_w - 50.0) / count as f32).max(46.0);
            for i in 0..count {
                let fr = RectF::new(sx + i as f32 * (item_w + 4.0), strip_y + 2.0, item_w, 24.0);
                if fr.contains(px, py) {
                    return IslandHit::ShelfFile(i);
                }
            }
        }
    }
    IslandHit::Body
}
