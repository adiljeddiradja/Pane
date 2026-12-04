use pane_core::{
    media_button_rects, quick_toggle_rects, AppEntry, ColorRgba, DockLayout, HitTarget, IconRgba,
    RectF, ThemeTokens, WidgetRenderModel,
};
use windows::core::w;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Brush, ID2D1DeviceContext, ID2D1Factory, ID2D1RenderTarget, D2D1_BITMAP_PROPERTIES1,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

fn inset(r: RectF) -> RectF {
    RectF::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0)
}

pub struct WidgetPainter<'a> {
    pub ctx: &'a ID2D1DeviceContext,
    pub dwrite: &'a IDWriteFactory,
    pub tokens: &'a ThemeTokens,
}

impl<'a> WidgetPainter<'a> {
    // ------------------------------------------------------------------ primitives

    pub fn d2d_color(c: ColorRgba) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        }
    }

    pub fn fill_rounded_rect(&self, r: RectF, radius: f32, color: ColorRgba) {
        unsafe {
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.x,
                    top: r.y,
                    right: r.right(),
                    bottom: r.bottom(),
                },
                radiusX: radius,
                radiusY: radius,
            };
            self.ctx.FillRoundedRectangle(&rr, &brush);
        }
    }

    pub fn stroke_rounded_rect(&self, r: RectF, radius: f32, color: ColorRgba, width: f32) {
        unsafe {
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.x,
                    top: r.y,
                    right: r.right(),
                    bottom: r.bottom(),
                },
                radiusX: radius,
                radiusY: radius,
            };
            self.ctx.DrawRoundedRectangle(&rr, &brush, width, None);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: ColorRgba) {
        unsafe {
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: radius,
                radiusY: radius,
            };
            self.ctx.FillEllipse(&el, &brush);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, color: ColorRgba, width: f32) {
        unsafe {
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: radius,
                radiusY: radius,
            };
            self.ctx.DrawEllipse(&el, &brush, width, None);
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: ColorRgba, width: f32) {
        unsafe {
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            self.ctx.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &brush,
                width,
                None,
            );
        }
    }

    /// Anti-aliased filled polygon (triangles for media icons, sparkline area, lightning bolt).
    pub fn fill_polygon(&self, pts: &[(f32, f32)], color: ColorRgba) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let Ok(factory): Result<ID2D1Factory, _> = self.ctx.GetFactory() else {
                return;
            };
            let Ok(geom) = factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geom.Open() else { return };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: pts[0].0,
                    y: pts[0].1,
                },
                D2D1_FIGURE_BEGIN_FILLED,
            );
            for p in &pts[1..] {
                sink.AddLine(D2D_POINT_2F { x: p.0, y: p.1 });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() {
                return;
            }
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            self.ctx.FillGeometry(&geom, &brush, None::<&ID2D1Brush>);
        }
    }

    /// Thin polyline arc (angles in degrees, y-down screen space).
    pub fn draw_arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, color: ColorRgba, width: f32) {
        let n = 10;
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..=n {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            let p = (cx + r * a.cos(), cy + r * a.sin());
            if let Some((px, py)) = prev {
                self.draw_line(px, py, p.0, p.1, color, width);
            }
            prev = Some(p);
        }
    }

    // ------------------------------------------------------------------ text

    fn text_format(&self, size: f32, weight: DWRITE_FONT_WEIGHT, align: i8) -> Option<IDWriteTextFormat> {
        unsafe {
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    w!("Segoe UI Variable"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-us"),
                )
                .ok()?;
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetTextAlignment(match align {
                -1 => DWRITE_TEXT_ALIGNMENT_LEADING,
                1 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_CENTER,
            });
            // Single line, long text is cut with a proper "…"
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trimming, &sign);
            }
            Some(fmt)
        }
    }

    fn draw_text_inner(
        &self,
        text: &str,
        r: RectF,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: i8,
        color: ColorRgba,
    ) {
        unsafe {
            let Some(fmt) = self.text_format(size, weight, align) else {
                return;
            };
            let Ok(brush) = self.ctx.CreateSolidColorBrush(&Self::d2d_color(color), None) else {
                return;
            };
            let wide: Vec<u16> = text.encode_utf16().collect();
            let rect = D2D_RECT_F {
                left: r.x,
                top: r.y,
                right: r.right(),
                bottom: r.bottom(),
            };
            self.ctx.DrawText(
                &wide,
                &fmt,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    /// `align`: -1 left, 0 centre, 1 right
    pub fn draw_text(&self, text: &str, r: RectF, size: f32, bold: bool, align: i8, color: ColorRgba) {
        let weight = if bold {
            DWRITE_FONT_WEIGHT_BOLD
        } else {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        };
        self.draw_text_inner(text, r, size, weight, align, color);
    }

    pub fn draw_text_regular(&self, text: &str, r: RectF, size: f32, align: i8, color: ColorRgba) {
        self.draw_text_inner(text, r, size, DWRITE_FONT_WEIGHT_NORMAL, align, color);
    }

    // ------------------------------------------------------------------ composite helpers

    pub fn fill_rounded_rect_vgrad(&self, r: RectF, radius: f32, top: ColorRgba, bottom: ColorRgba) {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: Self::d2d_color(top),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: Self::d2d_color(bottom),
                },
            ];
            let Ok(coll) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: r.x, y: r.y },
                endPoint: D2D_POINT_2F { x: r.x, y: r.bottom() },
            };
            let Ok(brush) = self.ctx.CreateLinearGradientBrush(&props, None, &coll) else {
                return;
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.x,
                    top: r.y,
                    right: r.right(),
                    bottom: r.bottom(),
                },
                radiusX: radius,
                radiusY: radius,
            };
            self.ctx.FillRoundedRectangle(&rr, &brush);
        }
    }

    pub fn stroke_rounded_rect_vgrad(
        &self,
        r: RectF,
        radius: f32,
        top: ColorRgba,
        bottom: ColorRgba,
        width: f32,
    ) {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: Self::d2d_color(top),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.5,
                    color: Self::d2d_color(ColorRgba::new(1.0, 1.0, 1.0, (top.a + bottom.a) * 0.25)),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: Self::d2d_color(bottom),
                },
            ];
            let Ok(coll) = ID2D1RenderTarget::CreateGradientStopCollection(
                self.ctx,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: r.x, y: r.y },
                endPoint: D2D_POINT_2F { x: r.x, y: r.bottom() },
            };
            let Ok(brush) = self.ctx.CreateLinearGradientBrush(&props, None, &coll) else {
                return;
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.x,
                    top: r.y,
                    right: r.right(),
                    bottom: r.bottom(),
                },
                radiusX: radius,
                radiusY: radius,
            };
            self.ctx.DrawRoundedRectangle(&rr, &brush, width, None);
        }
    }

    /// 3D frosted sub-capsule: vertical depth gradient + top specular glass bevel + soft rim.
    pub fn glass_card(&self, r: RectF, hovered: bool) {
        let (top, bot) = if hovered {
            (
                ColorRgba::new(0.18, 0.20, 0.25, 0.44),
                ColorRgba::new(0.08, 0.10, 0.14, 0.56),
            )
        } else {
            (
                ColorRgba::new(0.11, 0.13, 0.17, 0.36),
                ColorRgba::new(0.04, 0.05, 0.07, 0.50),
            )
        };
        self.fill_rounded_rect_vgrad(r, self.tokens.card_radius, top, bot);
        self.stroke_rounded_rect_vgrad(
            inset(r),
            self.tokens.card_radius,
            ColorRgba::new(1.0, 1.0, 1.0, if hovered { 0.14 } else { 0.08 }),
            ColorRgba::new(1.0, 1.0, 1.0, 0.02),
            0.75,
        );
    }

    pub fn draw_speaker_icon(&self, cx: f32, cy: f32, muted: bool, color: ColorRgba) {
        self.fill_rounded_rect(RectF::new(cx - 5.5, cy - 2.2, 3.2, 4.4), 0.8, color);
        self.fill_polygon(
            &[(cx - 2.6, cy - 2.2), (cx + 1.8, cy - 5.6), (cx + 1.8, cy + 5.6), (cx - 2.6, cy + 2.2)],
            color,
        );
        if muted {
            self.draw_line(cx - 6.0, cy + 6.0, cx + 7.0, cy - 6.0, ColorRgba::hex_rgb(0xFF453A, 1.0), 1.4);
        } else {
            self.draw_arc(cx + 2.0, cy, 3.8, -50.0, 50.0, color, 1.2);
            self.draw_arc(cx + 2.0, cy, 6.8, -50.0, 50.0, color, 1.2);
        }
    }

    pub fn draw_wifi_icon(&self, cx: f32, cy: f32, color: ColorRgba) {
        let base_y = cy + 4.5;
        self.fill_circle(cx, base_y, 1.4, color);
        for r in [4.4_f32, 8.0, 11.6] {
            self.draw_arc(cx, base_y, r, -135.0, -45.0, color, 1.5);
        }
    }

    pub fn draw_bluetooth_icon(&self, cx: f32, cy: f32, color: ColorRgba) {
        let s = 0.85;
        let pts = [
            (-3.6, -3.6),
            (3.6, 3.6),
            (0.0, 7.0),
            (0.0, -7.0),
            (3.6, -3.6),
            (-3.6, 3.6),
        ];
        for pair in pts.windows(2) {
            self.draw_line(
                cx + pair[0].0 * s,
                cy + pair[0].1 * s,
                cx + pair[1].0 * s,
                cy + pair[1].1 * s,
                color,
                1.4,
            );
        }
    }

    pub fn draw_chevron(&self, cx: f32, cy: f32, color: ColorRgba) {
        self.draw_line(cx - 2.0, cy - 4.0, cx + 2.0, cy, color, 1.5);
        self.draw_line(cx + 2.0, cy, cx - 2.0, cy + 4.0, color, 1.5);
    }

    /// Weather glyph: sun, partial sun + cloud, cloud, rain, snow, storm.
    pub fn draw_weather_icon(&self, cx: f32, cy: f32, size: f32, condition: &str) {
        let c = condition.to_ascii_lowercase();
        let sun = ColorRgba::hex_rgb(0xFFD60A, 1.0);
        let cloud = ColorRgba::new(1.0, 1.0, 1.0, 0.96);
        let s = size;

        let sunny = c.contains("clear");
        let partly = c.contains("partly");
        let rainy = c.contains("rain") || c.contains("drizzle") || c.contains("shower");
        let stormy = c.contains("thunder");
        let snowy = c.contains("snow");
        let has_cloud = !sunny;

        if sunny || partly {
            let (sx, sy, rad) = if has_cloud {
                (cx - s * 0.20, cy - s * 0.20, s * 0.20)
            } else {
                (cx, cy, s * 0.26)
            };
            self.fill_circle(sx, sy, rad, sun);
            if !has_cloud {
                for i in 0..8 {
                    let a = (i as f32 * 45.0).to_radians();
                    self.draw_line(
                        sx + a.cos() * (rad + 2.5),
                        sy + a.sin() * (rad + 2.5),
                        sx + a.cos() * (rad + 5.0),
                        sy + a.sin() * (rad + 5.0),
                        sun,
                        1.5,
                    );
                }
            }
        }
        if has_cloud {
            let (ox, oy) = if partly { (s * 0.06, s * 0.10) } else { (0.0, 0.0) };
            self.fill_rounded_rect(
                RectF::new(cx - s * 0.34 + ox, cy + s * 0.02 + oy, s * 0.68, s * 0.28),
                s * 0.14,
                cloud,
            );
            self.fill_circle(cx - s * 0.08 + ox, cy + s * 0.02 + oy, s * 0.20, cloud);
            self.fill_circle(cx + s * 0.14 + ox, cy + s * 0.08 + oy, s * 0.16, cloud);
            let y0 = cy + s * 0.34 + oy;
            if rainy {
                for i in 0..3 {
                    let x = cx - s * 0.16 + ox + i as f32 * s * 0.16;
                    self.draw_line(x, y0, x - 1.5, y0 + s * 0.16, ColorRgba::hex_rgb(0x64D2FF, 1.0), 1.5);
                }
            } else if snowy {
                for i in 0..3 {
                    let x = cx - s * 0.16 + ox + i as f32 * s * 0.16;
                    self.fill_circle(x, y0 + s * 0.06, 1.3, ColorRgba::new(1.0, 1.0, 1.0, 0.95));
                }
            } else if stormy {
                self.fill_polygon(
                    &[
                        (cx + ox + 1.5, y0 - 1.0),
                        (cx + ox - 3.0, y0 + s * 0.12),
                        (cx + ox, y0 + s * 0.12),
                        (cx + ox - 2.0, y0 + s * 0.26),
                        (cx + ox + 3.5, y0 + s * 0.06),
                        (cx + ox + 0.5, y0 + s * 0.06),
                    ],
                    sun,
                );
            }
        }
    }

    /// Draws a premultiplied BGRA bitmap (app icon or album cover) into `r`.
    pub fn draw_bitmap_rgba(&self, r: RectF, icon: &IconRgba, opacity: f32) {
        let dst = D2D_RECT_F {
            left: r.x,
            top: r.y,
            right: r.right(),
            bottom: r.bottom(),
        };
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        unsafe {
            if let Ok(bmp) = self.ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: icon.width,
                    height: icon.height,
                },
                Some(icon.bgra_premul.as_ptr() as *const _),
                icon.width * 4,
                &props,
            ) {
                self.ctx.DrawBitmap(
                    &bmp,
                    Some(&dst),
                    opacity,
                    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                );
            }
        }
    }

    /// Vector media glyphs. kind: 0 prev, 1 play, 2 pause, 3 next
    pub fn draw_media_glyph(&self, kind: u8, cx: f32, cy: f32, color: ColorRgba) {
        match kind {
            0 => {
                self.fill_rounded_rect(RectF::new(cx - 5.5, cy - 5.0, 1.8, 10.0), 0.9, color);
                self.fill_polygon(&[(cx + 5.0, cy - 5.0), (cx + 5.0, cy + 5.0), (cx - 3.0, cy)], color);
            }
            1 => {
                self.fill_polygon(
                    &[(cx - 3.5, cy - 5.5), (cx - 3.5, cy + 5.5), (cx + 5.5, cy)],
                    color,
                );
            }
            2 => {
                self.fill_rounded_rect(RectF::new(cx - 4.5, cy - 5.0, 3.0, 10.0), 1.0, color);
                self.fill_rounded_rect(RectF::new(cx + 1.5, cy - 5.0, 3.0, 10.0), 1.0, color);
            }
            _ => {
                self.fill_polygon(&[(cx - 5.0, cy - 5.0), (cx - 5.0, cy + 5.0), (cx + 3.0, cy)], color);
                self.fill_rounded_rect(RectF::new(cx + 3.7, cy - 5.0, 1.8, 10.0), 0.9, color);
            }
        }
    }

    // ------------------------------------------------------------------ widgets

    #[allow(clippy::too_many_arguments)]
    pub fn draw_widget(
        &self,
        r: RectF,
        model: &WidgetRenderModel,
        hovered: bool,
        apps: &[AppEntry],
        layout: &DockLayout,
        hover_target: &HitTarget,
        mag_scales: &[f32; 16],
        app_bounces: &[f32; 16],
        app_scales: &[f32; 16],
    ) {
        let t = self.tokens;
        let white = ColorRgba::hex_rgb(0xFFFFFF, 0.97);
        let soft = ColorRgba::new(1.0, 1.0, 1.0, 0.78);
        let track = ColorRgba::new(1.0, 1.0, 1.0, 0.16);

        match model {
            WidgetRenderModel::BatteryPill { percent, charging } => {
                // Glossy 3D sky-to-cobalt (or emerald when charging) pill matching Liquid Glass ref
                let (top_c, bot_c) = if *percent <= 20 && !*charging {
                    (ColorRgba::hex_rgb(0xFF6B6B, 0.96), ColorRgba::hex_rgb(0xDC2626, 0.98))
                } else if *charging {
                    (ColorRgba::hex_rgb(0x6BD0FF, 0.96), ColorRgba::hex_rgb(0x0B7BFF, 0.98))
                } else {
                    (ColorRgba::hex_rgb(0x52B8FF, 0.95), ColorRgba::hex_rgb(0x0066EE, 0.98))
                };
                self.fill_rounded_rect_vgrad(r, t.card_radius, top_c, bot_c);
                // Soft inner top gloss sheen
                let gloss = RectF::new(r.x + 2.0, r.y + 1.5, r.w - 4.0, r.h * 0.44);
                self.fill_rounded_rect_vgrad(
                    gloss,
                    (t.card_radius - 2.0).max(4.0),
                    ColorRgba::new(1.0, 1.0, 1.0, 0.34),
                    ColorRgba::new(1.0, 1.0, 1.0, 0.0),
                );
                self.stroke_rounded_rect_vgrad(
                    inset(r),
                    t.card_radius,
                    ColorRgba::new(1.0, 1.0, 1.0, 0.22),
                    ColorRgba::new(1.0, 1.0, 1.0, 0.05),
                    0.75,
                );
                let txt = if *charging {
                    format!("\u{26A1}{percent}")
                } else {
                    format!("{percent}")
                };
                self.draw_text(&txt, r, t.font_title + 0.5, true, 0, white);
            }

            WidgetRenderModel::MediaPlayerBar {
                playing,
                title,
                artist,
                tint,
            } => {
                let (top_c, bot_c) = tint
                    .map(|c| {
                        (
                            ColorRgba::new((c[0] * 1.25).min(1.0), (c[1] * 1.25).min(1.0), (c[2] * 1.25).min(1.0), 0.52),
                            ColorRgba::new(c[0] * 0.65, c[1] * 0.65, c[2] * 0.65, 0.62),
                        )
                    })
                    .unwrap_or((
                        ColorRgba::new(145.0 / 255.0, 68.0 / 255.0, 36.0 / 255.0, 0.50),
                        ColorRgba::new(72.0 / 255.0, 30.0 / 255.0, 18.0 / 255.0, 0.60),
                    ));
                self.fill_rounded_rect_vgrad(r, t.card_radius, top_c, bot_c);
                self.stroke_rounded_rect_vgrad(
                    inset(r),
                    t.card_radius,
                    ColorRgba::new(1.0, 1.0, 1.0, 0.12),
                    ColorRgba::new(1.0, 1.0, 1.0, 0.03),
                    0.75,
                );

                let label = if title.is_empty() {
                    "Nothing playing".to_string()
                } else if artist.is_empty() {
                    title.clone()
                } else {
                    format!("{title} \u{00B7} {artist}")
                };
                self.draw_text(
                    &label,
                    RectF::new(r.x + 12.0, r.y + 3.0, r.w - 24.0, r.h * 0.46),
                    12.0,
                    false,
                    0,
                    white,
                );

                let (prev_r, play_r, next_r) = media_button_rects(r);
                let hover_circle = |rect: RectF| {
                    self.fill_circle(
                        rect.x + rect.w * 0.5,
                        rect.y + rect.h * 0.5,
                        11.0,
                        ColorRgba::new(1.0, 1.0, 1.0, 0.20),
                    );
                };
                if matches!(hover_target, HitTarget::MediaPrev) {
                    hover_circle(prev_r);
                }
                if matches!(hover_target, HitTarget::MediaPlayPause) {
                    hover_circle(play_r);
                }
                if matches!(hover_target, HitTarget::MediaNext) {
                    hover_circle(next_r);
                }
                let mid = |rc: RectF| (rc.x + rc.w * 0.5, rc.y + rc.h * 0.5);
                let (px, py) = mid(prev_r);
                self.draw_media_glyph(0, px, py, white);
                let (px, py) = mid(play_r);
                self.draw_media_glyph(if *playing { 2 } else { 1 }, px, py, white);
                let (px, py) = mid(next_r);
                self.draw_media_glyph(3, px, py, white);
            }

            WidgetRenderModel::WeatherSkyCard {
                condition,
                city,
                temp_c,
            } => {
                let (top_c, bot_c) = if hovered {
                    (
                        ColorRgba::new(72.0 / 255.0, 148.0 / 255.0, 232.0 / 255.0, 0.62),
                        ColorRgba::new(32.0 / 255.0, 82.0 / 255.0, 168.0 / 255.0, 0.66),
                    )
                } else {
                    (
                        ColorRgba::new(60.0 / 255.0, 132.0 / 255.0, 218.0 / 255.0, 0.48),
                        ColorRgba::new(26.0 / 255.0, 68.0 / 255.0, 148.0 / 255.0, 0.54),
                    )
                };
                self.fill_rounded_rect_vgrad(r, t.card_radius, top_c, bot_c);
                self.stroke_rounded_rect_vgrad(
                    inset(r),
                    t.card_radius,
                    ColorRgba::new(1.0, 1.0, 1.0, 0.14),
                    ColorRgba::new(1.0, 1.0, 1.0, 0.04),
                    0.75,
                );

                self.draw_text(
                    condition,
                    RectF::new(r.x + 12.0, r.y + 4.0, r.w * 0.40, r.h * 0.46),
                    t.font_caption + 1.0,
                    true,
                    -1,
                    white,
                );
                self.draw_text_regular(
                    city,
                    RectF::new(r.x + 12.0, r.y + r.h * 0.48, r.w * 0.40, r.h * 0.40),
                    t.font_caption - 0.5,
                    -1,
                    soft,
                );
                let icon_cx = r.right() - 25.0;
                self.draw_weather_icon(icon_cx, r.y + r.h * 0.5, 28.0, condition);
                let temp_x = r.x + r.w * 0.42;
                self.draw_text(
                    &format!("{:.0}\u{00B0}", temp_c),
                    RectF::new(temp_x, r.y, (icon_cx - 17.0) - temp_x, r.h),
                    24.0,
                    true,
                    1,
                    white,
                );
            }

            WidgetRenderModel::ClockCard {
                hm,
                sec,
                date_line,
                weekend,
            } => {
                self.glass_card(r, hovered);
                let day_col = if *weekend {
                    ColorRgba::hex_rgb(0xFF453A, 1.0)
                } else {
                    ColorRgba::hex_rgb(0xFF9F0A, 1.0)
                };
                self.draw_text(
                    hm,
                    RectF::new(r.x + 12.0, r.y + 1.0, 64.0, r.h * 0.58),
                    21.0,
                    true,
                    -1,
                    t.text_primary,
                );
                self.draw_text_regular(
                    sec,
                    RectF::new(r.x + 12.0 + 58.0, r.y + 1.0, (r.w - 12.0 - 58.0 - 6.0).max(10.0), r.h * 0.58),
                    10.5,
                    -1,
                    t.text_muted,
                );
                self.draw_text(
                    date_line,
                    RectF::new(r.x + 12.0, r.y + r.h * 0.58, r.w - 20.0, r.h * 0.36),
                    t.font_caption,
                    true,
                    -1,
                    day_col,
                );
            }

            WidgetRenderModel::SliderTile {
                label,
                value_percent,
                muted,
                accent,
                is_brightness,
            } => {
                self.glass_card(r, hovered);
                let top_cy = r.y + r.h * 0.27;
                if *is_brightness {
                    self.stroke_circle(r.x + 15.0, top_cy, 3.2, t.text_secondary, 1.3);
                    for i in 0..8 {
                        let a = (i as f32 * 45.0).to_radians();
                        self.draw_line(
                            r.x + 15.0 + a.cos() * 5.2,
                            top_cy + a.sin() * 5.2,
                            r.x + 15.0 + a.cos() * 7.0,
                            top_cy + a.sin() * 7.0,
                            t.text_secondary,
                            1.1,
                        );
                    }
                } else {
                    self.draw_speaker_icon(r.x + 15.0, top_cy, *muted, t.text_secondary);
                }
                self.draw_text(
                    label,
                    RectF::new(r.x + 28.0, r.y + 2.0, r.w - 28.0 - 46.0, r.h * 0.50),
                    t.font_caption,
                    true,
                    -1,
                    t.text_primary,
                );
                self.draw_text_regular(
                    &format!("{value_percent}%"),
                    RectF::new(r.right() - 48.0, r.y + 2.0, 38.0, r.h * 0.50),
                    t.font_caption,
                    1,
                    t.text_secondary,
                );
                // Thick recessed glass pill slider matching the Liquid Glass reference image
                let bar = RectF::new(r.x + 10.0, r.y + r.h * 0.56, r.w - 20.0, 13.0);
                self.fill_rounded_rect_vgrad(
                    bar,
                    6.5,
                    ColorRgba::new(0.0, 0.0, 0.0, 0.38),
                    ColorRgba::new(1.0, 1.0, 1.0, 0.10),
                );
                let fill_w = (bar.w * (*value_percent as f32 / 100.0).clamp(0.0, 1.0)).max(13.0);
                let (f_top, f_bot) = if *muted {
                    (ColorRgba::new(1.0, 1.0, 1.0, 0.35), ColorRgba::new(1.0, 1.0, 1.0, 0.22))
                } else if *is_brightness {
                    (ColorRgba::hex_rgb(0xFFFFFF, 0.96), ColorRgba::hex_rgb(0xD8E2EE, 0.92))
                } else {
                    (ColorRgba::hex_rgb(0x47A8FF, 0.98), ColorRgba::hex_rgb(0x0A78FF, 0.98))
                };
                self.fill_rounded_rect_vgrad(
                    RectF::new(bar.x, bar.y, fill_w, bar.h),
                    6.5,
                    f_top,
                    f_bot,
                );
                // Crisp shadowed white thumb nested cleanly inside the pill track
                let thumb_x = (bar.x + fill_w - 6.5).clamp(bar.x + 6.5, bar.right() - 6.5);
                let thumb_y = bar.y + 6.5;
                self.fill_circle(thumb_x, thumb_y + 1.0, 6.2, ColorRgba::new(0.0, 0.0, 0.0, 0.28));
                self.fill_circle(thumb_x, thumb_y, 5.8, ColorRgba::hex_rgb(0xFFFFFF, 0.98));
            }

            WidgetRenderModel::QuickToggles { wifi_on, bt_on } => {
                let (wifi_r, bt_r) = quick_toggle_rects(r);
                let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);
                for (idx, (cap, on)) in [(wifi_r, *wifi_on), (bt_r, *bt_on)].into_iter().enumerate() {
                    let is_hov = match (idx, hover_target) {
                        (0, HitTarget::QuickToggleWifi(_)) | (0, HitTarget::QuickToggleWifiChevron(_)) => true,
                        (1, HitTarget::QuickToggleBluetooth(_))
                        | (1, HitTarget::QuickToggleBluetoothChevron(_)) => true,
                        _ => false,
                    };
                    let radius = cap.h * 0.5;
                    let bg = if on {
                        ColorRgba::new(10.0 / 255.0, 132.0 / 255.0, 1.0, if is_hov { 0.34 } else { 0.26 })
                    } else if is_hov {
                        t.card_bg_hover
                    } else {
                        t.card_bg
                    };
                    self.fill_rounded_rect(cap, radius, bg);
                    self.stroke_rounded_rect(
                        inset(cap),
                        radius,
                        if on { blue.with_alpha(0.75) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.07) },
                        if on { 1.0 } else { 0.75 },
                    );
                    let icon_col = if on { blue } else { t.text_secondary };
                    let div_x = cap.x + cap.w * 0.66;
                    let icon_cx = cap.x + (div_x - cap.x) * 0.5;
                    let cy = cap.y + cap.h * 0.5;
                    if idx == 0 {
                        self.draw_wifi_icon(icon_cx, cy, icon_col);
                    } else {
                        self.draw_bluetooth_icon(icon_cx, cy, icon_col);
                    }
                    self.draw_line(div_x, cap.y + 9.0, div_x, cap.bottom() - 9.0, ColorRgba::new(1.0, 1.0, 1.0, 0.16), 1.0);
                    self.draw_chevron(div_x + (cap.right() - div_x) * 0.5, cy, t.text_secondary);
                }
            }

            WidgetRenderModel::DualBars {
                left_label,
                left_val,
                right_label,
                right_val,
            } => {
                self.glass_card(r, hovered);
                let rows = [
                    (left_label, *left_val, ColorRgba::hex_rgb(0x0A84FF, 1.0), r.y + 5.0),
                    (right_label, *right_val, ColorRgba::hex_rgb(0x30D158, 1.0), r.y + r.h * 0.5 + 1.0),
                ];
                for (label, val, col, y) in rows {
                    self.draw_text(label, RectF::new(r.x + 10.0, y, 40.0, 12.0), 9.5, true, -1, t.text_muted);
                    self.draw_text(
                        &format!("{val}%"),
                        RectF::new(r.right() - 48.0, y, 38.0, 12.0),
                        10.0,
                        true,
                        1,
                        t.text_primary,
                    );
                    let bar = RectF::new(r.x + 10.0, y + 13.0, r.w - 20.0, 3.0);
                    self.fill_rounded_rect(bar, 1.5, track);
                    let fw = bar.w * (val as f32 / 100.0).clamp(0.0, 1.0);
                    if fw > 0.5 {
                        self.fill_rounded_rect(RectF::new(bar.x, bar.y, fw.max(3.0), bar.h), 1.5, col);
                    }
                }
            }

            WidgetRenderModel::SparklineCard {
                title,
                value,
                samples,
                accent,
            } => {
                self.glass_card(r, hovered);
                self.draw_text(title, RectF::new(r.x + 10.0, r.y + 3.0, 40.0, 13.0), 9.5, true, -1, t.text_muted);
                self.draw_text(
                    value,
                    RectF::new(r.x + 40.0, r.y + 3.0, r.w - 50.0, 13.0),
                    t.font_caption,
                    true,
                    1,
                    t.text_primary,
                );
                if samples.len() >= 2 {
                    let gx = r.x + 10.0;
                    let gw = r.w - 20.0;
                    let gy = r.y + 19.0;
                    let gh = r.h - 25.0;
                    let step = gw / (samples.len() - 1) as f32;
                    let pt = |i: usize| (gx + i as f32 * step, gy + gh * (1.0 - samples[i].clamp(0.0, 1.0)));
                    let mut area: Vec<(f32, f32)> = Vec::with_capacity(samples.len() + 2);
                    area.push((gx, gy + gh));
                    for i in 0..samples.len() {
                        area.push(pt(i));
                    }
                    area.push((gx + gw, gy + gh));
                    self.fill_polygon(&area, accent.with_alpha(0.16));
                    for i in 0..samples.len() - 1 {
                        let (x1, y1) = pt(i);
                        let (x2, y2) = pt(i + 1);
                        self.draw_line(x1, y1, x2, y2, *accent, 1.4);
                    }
                }
            }

            WidgetRenderModel::BarMetric {
                label,
                value_text,
                ratio,
                accent,
            } => {
                self.glass_card(r, hovered);
                self.draw_text(
                    value_text,
                    RectF::new(r.x + 10.0, r.y + 2.0, r.w - 20.0, r.h * 0.48),
                    t.font_title,
                    true,
                    -1,
                    t.text_primary,
                );
                self.draw_text_regular(
                    label,
                    RectF::new(r.x + 10.0, r.y + r.h * 0.46, r.w - 20.0, 12.0),
                    9.5,
                    -1,
                    t.text_muted,
                );
                let bar = RectF::new(r.x + 10.0, r.bottom() - 9.0, r.w - 20.0, 3.0);
                self.fill_rounded_rect(bar, 1.5, track);
                let fw = bar.w * ratio.clamp(0.0, 1.0);
                if fw > 0.5 {
                    self.fill_rounded_rect(RectF::new(bar.x, bar.y, fw.max(3.0), bar.h), 1.5, *accent);
                }
            }

            WidgetRenderModel::MetricCard {
                primary,
                secondary,
                accent,
            } => {
                self.glass_card(r, hovered);
                self.draw_text(
                    primary,
                    RectF::new(r.x + 10.0, r.y + 3.0, r.w - 20.0, r.h * 0.52),
                    t.font_title,
                    true,
                    -1,
                    *accent,
                );
                self.draw_text_regular(
                    secondary,
                    RectF::new(r.x + 10.0, r.y + r.h * 0.52, r.w - 20.0, r.h * 0.40),
                    t.font_caption - 0.5,
                    -1,
                    t.text_muted,
                );
            }

            WidgetRenderModel::ScreenTimeCard {
                total_text,
                hourly_bars,
            } => {
                self.glass_card(r, hovered);
                self.draw_text_regular("Screen Time", RectF::new(r.x + 10.0, r.y + 4.0, r.w * 0.5, 13.0), 9.5, -1, t.text_muted);
                self.draw_text(
                    total_text,
                    RectF::new(r.x + 10.0, r.y + 17.0, r.w * 0.52, r.h - 21.0),
                    t.font_title,
                    true,
                    -1,
                    t.text_primary,
                );
                let chart_x = r.x + r.w * 0.56;
                let chart_w = r.w * 0.38;
                let bar_w = (chart_w / hourly_bars.len() as f32).max(2.0) - 1.5;
                for (i, &val) in hourly_bars.iter().enumerate() {
                    let bh = val.clamp(0.05, 1.0) * (r.h - 14.0);
                    let bx = chart_x + i as f32 * (bar_w + 1.5);
                    self.fill_rounded_rect(
                        RectF::new(bx, r.bottom() - 7.0 - bh, bar_w, bh),
                        1.2,
                        ColorRgba::hex_rgb(0x0A84FF, 1.0),
                    );
                }
            }

            WidgetRenderModel::TimerCard {
                title,
                subtitle,
                time_display,
                running,
                accent,
            } => {
                self.glass_card(r, hovered);
                self.draw_text(
                    &format!("{title} {subtitle}"),
                    RectF::new(r.x + 12.0, r.y + 4.0, r.w - 48.0, 13.0),
                    t.font_caption - 0.5,
                    true,
                    -1,
                    *accent,
                );
                self.draw_text(
                    time_display,
                    RectF::new(r.x + 12.0, r.y + 16.0, r.w - 50.0, r.h - 20.0),
                    t.font_title + 2.0,
                    true,
                    -1,
                    t.text_primary,
                );
                let bx = r.right() - 20.0;
                let by = r.y + r.h * 0.5;
                self.fill_circle(bx, by, 11.0, *accent);
                self.draw_media_glyph(if *running { 2 } else { 1 }, bx, by, white);
            }

            WidgetRenderModel::TodoSummary { remaining, items } => {
                self.glass_card(r, hovered);
                let cx = r.x + 22.0;
                let cy = r.y + r.h * 0.5;
                self.stroke_circle(cx, cy, 12.0, ColorRgba::hex_rgb(0x0A84FF, 1.0), 2.0);
                self.draw_text(
                    &format!("{remaining}"),
                    RectF::new(cx - 12.0, cy - 10.0, 24.0, 20.0),
                    t.font_caption,
                    true,
                    0,
                    t.text_primary,
                );
                for (i, (txt, done)) in items.iter().take(2).enumerate() {
                    let prefix = if *done { "\u{25CF}" } else { "\u{25CB}" };
                    self.draw_text_regular(
                        &format!("{prefix} {txt}"),
                        RectF::new(r.x + 40.0, r.y + 5.0 + i as f32 * 16.0, r.w - 48.0, 15.0),
                        t.font_caption,
                        -1,
                        t.text_secondary,
                    );
                }
            }

            WidgetRenderModel::NotePreview { title, excerpt } => {
                self.glass_card(r, hovered);
                self.fill_rounded_rect(
                    RectF::new(r.x + 9.0, r.y + 9.0, 20.0, r.h - 18.0),
                    5.0,
                    ColorRgba::hex_rgb(0xFF9F0A, 1.0),
                );
                self.draw_text(
                    title,
                    RectF::new(r.x + 36.0, r.y + 5.0, r.w - 44.0, 16.0),
                    t.font_caption + 0.5,
                    true,
                    -1,
                    t.text_primary,
                );
                self.draw_text_regular(
                    excerpt,
                    RectF::new(r.x + 36.0, r.y + 20.0, r.w - 44.0, r.h - 24.0),
                    t.font_caption - 1.0,
                    -1,
                    t.text_muted,
                );
            }

            WidgetRenderModel::AppDockPlaceholder => {
                // Start button: uniform squircle glass tile matching every app icon
                if let Some(sb) = layout.start_button {
                    let sc = (sb.w / 34.0).max(0.8);
                    let hov = matches!(hover_target, HitTarget::StartButton);
                    let rad = 9.5 * sc;
                    self.fill_rounded_rect_vgrad(
                        sb,
                        rad,
                        ColorRgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 }),
                        ColorRgba::new(0.07, 0.08, 0.11, if hov { 0.72 } else { 0.58 }),
                    );
                    self.stroke_rounded_rect_vgrad(
                        inset(sb),
                        rad,
                        ColorRgba::new(1.0, 1.0, 1.0, if hov { 0.24 } else { 0.14 }),
                        ColorRgba::new(1.0, 1.0, 1.0, 0.03),
                        0.75,
                    );
                    let m = sb.w * 0.28;
                    let g = 1.8 * sc;
                    let q = (sb.w - m * 2.0 - g) * 0.5;
                    let c = ColorRgba::hex_rgb(0xFFFFFF, 0.96);
                    self.fill_rounded_rect(RectF::new(sb.x + m, sb.y + m, q, q), 1.2, c);
                    self.fill_rounded_rect(RectF::new(sb.x + m + q + g, sb.y + m, q, q), 1.2, c);
                    self.fill_rounded_rect(RectF::new(sb.x + m, sb.y + m + q + g, q, q), 1.2, c);
                    self.fill_rounded_rect(RectF::new(sb.x + m + q + g, sb.y + m + q + g, q, q), 1.2, c);
                }

                for (slot_pos, app_slot) in layout.app_icons.iter().enumerate() {
                    let Some(app) = apps.get(app_slot.app_index) else {
                        continue;
                    };
                    let mag = mag_scales.get(slot_pos + 1).copied().unwrap_or(1.0);
                    let bounce = app_bounces.get(slot_pos + 1).copied().unwrap_or(0.0).clamp(-4.0, 12.0);
                    let appear = app_scales.get(slot_pos + 1).copied().unwrap_or(1.0).clamp(0.2, 1.15);
                    let hov_t = ((mag - 1.0) / 0.44).clamp(0.0, 1.0);
                    let lift = hov_t * 3.5 + bounce;
                    let aw = app_slot.bounds.w * appear;
                    let ah = app_slot.bounds.h * appear;
                    let mr = RectF::new(
                        app_slot.bounds.x + (app_slot.bounds.w - aw) * 0.5,
                        app_slot.bounds.y + (app_slot.bounds.h - ah) * 0.5 - lift,
                        aw,
                        ah,
                    );
                    let sc = (mr.w / 34.0).max(0.8);
                    let rad = 9.5 * sc;
                    let is_hov = matches!(hover_target, HitTarget::AppIcon(i) if *i == app_slot.app_index);

                    // Uniform squircle glass tile with smooth spring-interpolated hover glow
                    let boost = if is_hov { hov_t.max(0.7) } else { hov_t * 0.55 };
                    let (tile_top, tile_bot, rim_top) = if app.is_active {
                        (
                            ColorRgba::new(1.0, 1.0, 1.0, 0.14 + 0.08 * boost),
                            ColorRgba::new(0.09, 0.12, 0.18, 0.60 + 0.08 * boost),
                            0.18 + 0.10 * boost,
                        )
                    } else {
                        (
                            ColorRgba::new(1.0, 1.0, 1.0, 0.09 + 0.11 * boost),
                            ColorRgba::new(0.07, 0.09, 0.13, 0.52 + 0.14 * boost),
                            0.12 + 0.14 * boost,
                        )
                    };
                    self.fill_rounded_rect_vgrad(mr, rad, tile_top, tile_bot);
                    self.stroke_rounded_rect_vgrad(
                        inset(mr),
                        rad,
                        ColorRgba::new(1.0, 1.0, 1.0, rim_top),
                        ColorRgba::new(1.0, 1.0, 1.0, 0.03),
                        0.75,
                    );

                    if let Some(icon) = &app.icon {
                        let pad = (mr.w * 0.16).max(4.5);
                        self.draw_bitmap_rgba(
                            RectF::new(mr.x + pad, mr.y + pad, mr.w - pad * 2.0, mr.h - pad * 2.0),
                            icon,
                            1.0,
                        );
                    } else {
                        self.fill_rounded_rect(
                            RectF::new(mr.x + 2.0, mr.y + 2.0, mr.w - 4.0, mr.h - 4.0),
                            (rad - 1.5).max(4.0),
                            ColorRgba::hex_rgb(0x0A84FF, 0.45),
                        );
                        let ch = app.name.chars().next().unwrap_or('A').to_uppercase().to_string();
                        self.draw_text(&ch, mr, (14.0 * sc).min(20.0), true, 0, white);
                    }

                    if app.badge > 0 {
                        let text = if app.badge >= 99 {
                            "99+".to_string()
                        } else {
                            format!("{}", app.badge)
                        };
                        let rad = if text.len() > 2 { 8.5 } else { 7.5 };
                        let bx = mr.right() - 2.0;
                        let by = mr.y + 2.0;
                        self.fill_circle(bx, by, rad + 1.0, ColorRgba::new(0.0, 0.0, 0.0, 0.25));
                        self.fill_circle(bx, by, rad, ColorRgba::hex_rgb(0xFF3B30, 1.0));
                        self.draw_text(
                            &text,
                            RectF::new(bx - rad - 2.0, by - rad, rad * 2.0 + 4.0, rad * 2.0),
                            8.5,
                            true,
                            0,
                            ColorRgba::hex_rgb(0xFFFFFF, 1.0),
                        );
                    }

                    if app.is_running {
                        let col = if app.is_active {
                            ColorRgba::hex_rgb(0x0A84FF, 1.0)
                        } else {
                            ColorRgba::hex_rgb(0xFFFFFF, 0.85)
                        };
                        self.fill_circle(mr.x + mr.w * 0.5, mr.bottom() + 3.5, if app.is_active { 2.3 } else { 1.8 }, col);
                    }
                }
            }
        }
    }
}
