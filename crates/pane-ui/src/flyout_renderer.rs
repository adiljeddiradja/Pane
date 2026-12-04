use pane_core::{ColorRgba, FlyoutCard, RectF, ThemeTokens};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const FLYOUT_W: f32 = 340.0;
pub const FLYOUT_H: f32 = 250.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyoutHit {
    None,
    Close,
    Refresh,
}

pub fn render_flyout(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    card: &FlyoutCard,
    tokens: &ThemeTokens,
) {
    unsafe {
        surface.d2d_ctx.BeginDraw();
        surface.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));

        let painter = WidgetPainter {
            ctx: &surface.d2d_ctx,
            dwrite: &gpu.dwrite_factory,
            tokens,
        };

        painter.fill_rounded_rect(
            RectF::new(0.0, 0.0, FLYOUT_W, FLYOUT_H),
            12.0,
            ColorRgba::hex_rgb(0x161922, 0.58),
        );
        painter.stroke_rounded_rect(
            RectF::new(0.5, 0.5, FLYOUT_W - 1.0, FLYOUT_H - 1.0),
            16.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.14),
            1.0,
        );

        // Header
        painter.draw_text(
            &card.title,
            RectF::new(18.0, 14.0, 180.0, 26.0),
            15.5,
            true,
            -1,
            ColorRgba::hex_rgb(0xFFFFFF, 0.98),
        );
        if let Some(badge) = &card.badge {
            let br = RectF::new(112.0, 17.0, 44.0, 20.0);
            painter.fill_rounded_rect(br, 6.0, ColorRgba::hex_rgb(0x262C38, 0.95));
            painter.draw_text(badge, br, 10.5, true, 0, ColorRgba::hex_rgb(0xCBD5E1, 0.95));
        }

        let close_r = RectF::new(FLYOUT_W - 38.0, 14.0, 24.0, 24.0);
        painter.draw_text("×", close_r, 16.0, true, 0, ColorRgba::hex_rgb(0x94A3B8, 0.95));

        painter.draw_line(
            16.0,
            48.0,
            FLYOUT_W - 16.0,
            48.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.08),
            1.0,
        );

        // Progress rows (matching ai-cards-chatgpt-gemini.webp)
        let mut ry = 60.0;
        for row in card.rows.iter().take(4) {
            painter.draw_text(
                &row.label,
                RectF::new(18.0, ry, 110.0, 18.0),
                12.5,
                true,
                -1,
                ColorRgba::hex_rgb(0xF8FAFC, 0.96),
            );
            painter.draw_text_regular(
                &row.sublabel,
                RectF::new(130.0, ry, 120.0, 18.0),
                11.0,
                1,
                ColorRgba::hex_rgb(0x94A3B8, 0.90),
            );
            painter.draw_text(
                &row.value_text,
                RectF::new(FLYOUT_W - 72.0, ry, 54.0, 18.0),
                12.5,
                true,
                1,
                ColorRgba::hex_rgb(0xFFFFFF, 0.98),
            );
            if let Some(pct) = row.progress {
                let bar = RectF::new(18.0, ry + 22.0, FLYOUT_W - 36.0, 6.0);
                painter.fill_rounded_rect(bar, 3.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
                painter.fill_rounded_rect(
                    RectF::new(bar.x, bar.y, (bar.w * pct.clamp(0.02, 1.0)).max(6.0), bar.h),
                    3.0,
                    row.accent,
                );
            }
            ry += 38.0;
        }

        // Footer + Refresh button
        painter.draw_text_regular(
            &card.footer_note,
            RectF::new(18.0, FLYOUT_H - 40.0, 210.0, 24.0),
            10.5,
            -1,
            ColorRgba::hex_rgb(0x94A3B8, 0.85),
        );
        if card.has_refresh {
            let ref_r = RectF::new(FLYOUT_W - 92.0, FLYOUT_H - 42.0, 74.0, 28.0);
            painter.fill_rounded_rect(ref_r, 8.0, ColorRgba::hex_rgb(0x242A36, 0.95));
            painter.draw_text("Refresh", ref_r, 11.5, true, 0, ColorRgba::hex_rgb(0xFFFFFF, 0.96));
        }

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

pub fn flyout_hit_test(px: f32, py: f32, has_refresh: bool) -> FlyoutHit {
    if RectF::new(FLYOUT_W - 38.0, 14.0, 24.0, 24.0).contains(px, py) {
        return FlyoutHit::Close;
    }
    if has_refresh && RectF::new(FLYOUT_W - 92.0, FLYOUT_H - 42.0, 74.0, 28.0).contains(px, py) {
        return FlyoutHit::Refresh;
    }
    FlyoutHit::None
}
