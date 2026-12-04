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
            ColorRgba::new(0.11, 0.13, 0.17, 0.88),
            ColorRgba::new(0.06, 0.07, 0.10, 0.92),
        );
        p.stroke_rounded_rect_vgrad(
            RectF::new(0.5, 0.5, PREVIEW_W - 1.0, PREVIEW_H - 1.0),
            16.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.22),
            ColorRgba::new(1.0, 1.0, 1.0, 0.05),
            0.85,
        );

        // Header: app icon + name + close button
        let icon_r = RectF::new(10.0, 9.0, 18.0, 18.0);
        if let Some(icon) = &app.icon {
            p.draw_bitmap_rgba(icon_r, icon, 1.0);
        } else {
            p.fill_rounded_rect(icon_r, 5.0, ColorRgba::hex_rgb(0x0A84FF, 0.85));
            let ch = app.name.chars().next().unwrap_or('A').to_uppercase().to_string();
            p.draw_text(&ch, icon_r, 9.5, true, 0, white);
        }
        p.draw_text(
            &app.name,
            RectF::new(34.0, 8.0, PREVIEW_W - 70.0, 20.0),
            11.5,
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
        p.draw_text("\u{00D7}", close_r, 13.0, true, 0, white);

        // Recessed viewport backdrop where DwmRegisterThumbnail composites live GPU video
        let vp = RectF::new(PREVIEW_VP_X, PREVIEW_VP_Y, PREVIEW_VP_W, PREVIEW_VP_H);
        p.fill_rounded_rect(vp, 9.0, ColorRgba::new(0.0, 0.0, 0.0, 0.36));
        p.stroke_rounded_rect(
            RectF::new(vp.x + 0.5, vp.y + 0.5, vp.w - 1.0, vp.h - 1.0),
            9.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.08),
            0.75,
        );

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

pub fn preview_hit_test(px: f32, py: f32) -> PreviewHit {
    if RectF::new(PREVIEW_W - 30.0, 6.0, 24.0, 24.0).contains(px, py) {
        return PreviewHit::Close;
    }
    if RectF::new(0.0, 0.0, PREVIEW_W, PREVIEW_H).contains(px, py) {
        return PreviewHit::Body;
    }
    PreviewHit::None
}
