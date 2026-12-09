use pane_core::{AppEntry, ColorRgba, DockState, RectF, ThemeTokens};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const PREVIEW_W: f32 = 248.0;
pub const PREVIEW_H: f32 = 176.0;

pub const PREVIEW_VP_X: f32 = 10.0;
pub const PREVIEW_VP_Y: f32 = 36.0;
pub const PREVIEW_VP_W: f32 = 228.0;
pub const PREVIEW_VP_H: f32 = 130.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewHit {
    None,
    Body,
    Close,
    FocusWindow(isize),
    CloseWindow(isize),
}

pub fn render_preview(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    app: &AppEntry,
    close_hovered: bool,
) {
    let tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    let white = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
    let muted = ColorRgba::hex_rgb(0xCBD5E1, 0.80);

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

        // Frosted glass card shell
        p.fill_rounded_rect_vgrad(
            RectF::new(0.0, 0.0, PREVIEW_W, PREVIEW_H),
            16.0,
            ColorRgba::new(0.08, 0.10, 0.14, 0.92),
            ColorRgba::new(0.05, 0.06, 0.09, 0.95),
        );
        p.stroke_rounded_rect_vgrad(
            RectF::new(0.5, 0.5, PREVIEW_W - 1.0, PREVIEW_H - 1.0),
            16.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.24),
            ColorRgba::new(1.0, 1.0, 1.0, 0.06),
            0.85,
        );

        // Header: app icon + name + close button
        let icon_r = RectF::new(10.0, 9.0, 18.0, 18.0);
        if let Some(icon) = &app.icon {
            p.draw_bitmap_rgba(icon_r, icon, 1.0);
        } else {
            p.draw_ios_app_fallback_icon(icon_r, &app.name, &app.exe_path);
        }
        let header_title = if app.windows.len() > 1 {
            format!("{} ({} windows)", app.name, app.windows.len())
        } else {
            app.name.clone()
        };
        p.draw_text(
            &header_title,
            RectF::new(34.0, 8.0, PREVIEW_W - 70.0, 20.0),
            11.0,
            true,
            -1,
            white,
        );

        let close_r = RectF::new(PREVIEW_W - 28.0, 8.0, 20.0, 20.0);
        p.fill_circle(
            close_r.x + 10.0,
            close_r.y + 10.0,
            10.0,
            if close_hovered {
                ColorRgba::hex_rgb(0xFF453A, 0.90)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.12)
            },
        );
        p.draw_ios_close(close_r.x + 10.0, close_r.y + 10.0, 3.6, white);

        if app.windows.len() > 1 {
            // Multi-window glass list: click title to focus, click small × to close that window
            let mut y = 36.0;
            for (idx, (_hwnd, title)) in app.windows.iter().take(4).enumerate() {
                let row = RectF::new(10.0, y, PREVIEW_W - 20.0, 29.0);
                p.fill_rounded_rect(
                    row,
                    8.0,
                    if idx == 0 {
                        ColorRgba::hex_rgb(0x0A84FF, 0.20)
                    } else {
                        ColorRgba::new(1.0, 1.0, 1.0, 0.07)
                    },
                );
                p.stroke_rounded_rect(row, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.10), 0.75);
                p.draw_text_regular(
                    title,
                    RectF::new(row.x + 8.0, row.y, row.w - 34.0, row.h),
                    10.2,
                    -1,
                    if idx == 0 { white } else { muted },
                );
                let xbtn = RectF::new(row.right() - 22.0, row.y + 5.5, 18.0, 18.0);
                p.fill_circle(
                    xbtn.x + 9.0,
                    xbtn.y + 9.0,
                    9.0,
                    ColorRgba::new(1.0, 1.0, 1.0, 0.12),
                );
                p.draw_ios_close(xbtn.x + 9.0, xbtn.y + 9.0, 3.2, white);
                y += 33.0;
            }
        } else {
            // Single window: recessed viewport backdrop where DwmRegisterThumbnail composites live GPU video
            let vp = RectF::new(PREVIEW_VP_X, PREVIEW_VP_Y, PREVIEW_VP_W, PREVIEW_VP_H);
            p.fill_rounded_rect(vp, 9.0, ColorRgba::new(0.0, 0.0, 0.0, 0.36));
            p.stroke_rounded_rect(
                RectF::new(vp.x + 0.5, vp.y + 0.5, vp.w - 1.0, vp.h - 1.0),
                9.0,
                ColorRgba::new(1.0, 1.0, 1.0, 0.08),
                0.75,
            );
        }

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

pub fn preview_hit_test(app: Option<&AppEntry>, px: f32, py: f32) -> PreviewHit {
    if RectF::new(PREVIEW_W - 30.0, 6.0, 24.0, 24.0).contains(px, py) {
        return PreviewHit::Close;
    }
    if let Some(a) = app {
        if a.windows.len() > 1 {
            let mut y = 36.0;
            for &(hwnd, _) in a.windows.iter().take(4) {
                let row = RectF::new(10.0, y, PREVIEW_W - 20.0, 29.0);
                if row.contains(px, py) {
                    if RectF::new(row.right() - 24.0, row.y + 3.0, 22.0, 22.0).contains(px, py) {
                        return PreviewHit::CloseWindow(hwnd);
                    }
                    return PreviewHit::FocusWindow(hwnd);
                }
                y += 33.0;
            }
        }
    }
    if RectF::new(0.0, 0.0, PREVIEW_W, PREVIEW_H).contains(px, py) {
        return PreviewHit::Body;
    }
    PreviewHit::None
}
