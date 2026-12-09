use pane_core::{ColorRgba, DockState, Particle, ParticleKind, PetPose, PetSprite, RectF, ThemeTokens};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_POINT_2F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory, D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE, D2D1_LINE_JOIN_ROUND,
    D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_STROKE_STYLE_PROPERTIES,
};

/// Window edge (DIP) for a given sprite size: leaves headroom above for hops, headphones & particles.
pub fn pet_window_dip(sprite_dip: f32) -> f32 {
    (sprite_dip * 2.1).round()
}

/// Window size `(width, height)` in DIP: widens gently when the hydration speech bubble is shown.
pub fn pet_window_size(sprite_dip: f32, has_bubble: bool) -> (f32, f32) {
    let base = pet_window_dip(sprite_dip);
    if has_bubble {
        (base.max(264.0), base + 44.0)
    } else {
        (base, base)
    }
}

/// Sprite rect inside the pet window (feet rest 7 DIP above the bottom edge so walking paws have room).
pub fn pet_sprite_rect_in(win_w: f32, win_h: f32, sprite_dip: f32) -> RectF {
    RectF::new((win_w - sprite_dip) * 0.5, win_h - 7.0 - sprite_dip, sprite_dip, sprite_dip)
}

/// Sprite rect inside the square pet window.
pub fn pet_sprite_rect(sprite_dip: f32) -> RectF {
    let win = pet_window_dip(sprite_dip);
    pet_sprite_rect_in(win, win, sprite_dip)
}

unsafe fn stroke_quad_bezier(
    ctx: &ID2D1DeviceContext,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    color: ColorRgba,
    width: f32,
) {
    let Ok(factory): Result<ID2D1Factory, _> = ctx.GetFactory() else {
        return;
    };
    let Ok(geom) = factory.CreatePathGeometry() else {
        return;
    };
    let Ok(sink) = geom.Open() else {
        return;
    };
    sink.BeginFigure(D2D_POINT_2F { x: p0.0, y: p0.1 }, D2D1_FIGURE_BEGIN_HOLLOW);
    sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: p1.0, y: p1.1 },
        point2: D2D_POINT_2F { x: p2.0, y: p2.1 },
    });
    sink.EndFigure(D2D1_FIGURE_END_OPEN);
    if sink.Close().is_err() {
        return;
    }
    let style_props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        ..Default::default()
    };
    let style = factory.CreateStrokeStyle(&style_props, None).ok();
    let Ok(brush) = ctx.CreateSolidColorBrush(&WidgetPainter::d2d_color(color), None) else {
        return;
    };
    ctx.DrawGeometry(&geom, &brush, width, style.as_ref());
}

unsafe fn fill_ellipse(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: ColorRgba,
) {
    let Ok(brush) = ctx.CreateSolidColorBrush(&WidgetPainter::d2d_color(color), None) else {
        return;
    };
    let el = D2D1_ELLIPSE {
        point: D2D_POINT_2F { x: cx, y: cy },
        radiusX: rx,
        radiusY: ry,
    };
    ctx.FillEllipse(&el, &brush);
}

unsafe fn stroke_ellipse(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: ColorRgba,
    width: f32,
) {
    let Ok(brush) = ctx.CreateSolidColorBrush(&WidgetPainter::d2d_color(color), None) else {
        return;
    };
    let el = D2D1_ELLIPSE {
        point: D2D_POINT_2F { x: cx, y: cy },
        radiusX: rx,
        radiusY: ry,
    };
    ctx.DrawEllipse(&el, &brush, width, None);
}

/// Draws a single translucent cyan glass cat paw at (x, y).
unsafe fn draw_glass_paw(
    ctx: &ID2D1DeviceContext,
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    alpha: f32,
    is_back: bool,
) {
    let cyan = if is_back {
        ColorRgba::hex_rgb(0x1EA7D8, 1.0)
    } else {
        ColorRgba::hex_rgb(0x4EE8FF, 1.0)
    };
    // Soft outer glow
    fill_ellipse(ctx, x, y, rx * 1.45, ry * 1.45, cyan.with_alpha(0.24 * alpha));
    // Translucent obsidian-cyan glass paw body
    fill_ellipse(
        ctx,
        x,
        y,
        rx,
        ry,
        ColorRgba::new(0.08, 0.24, 0.34, 0.88 * alpha),
    );
    // Glowing cyan glass rim
    stroke_ellipse(ctx, x, y, rx, ry, cyan.with_alpha(0.92 * alpha), 1.25);
    // Specular highlight dot
    fill_ellipse(
        ctx,
        x - rx * 0.25,
        y - ry * 0.25,
        rx * 0.35,
        ry * 0.30,
        ColorRgba::new(0.88, 0.99, 1.0, 0.65 * alpha),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn render_pet(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    sprite: &PetSprite,
    sprite_dip: f32,
    pose: &PetPose,
    _facing: f32,
    particles: &[Particle],
) {
    let tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    let (win_w, win_h) = pet_window_size(sprite_dip, pose.hydration_bubble);
    let rect = pet_sprite_rect_in(win_w, win_h, sprite_dip);
    let base_cyan = if state.config.adaptive_wallpaper_tint {
        state.wallpaper_accent.unwrap_or(ColorRgba::hex_rgb(0x38D6FF, 1.0))
    } else {
        ColorRgba::hex_rgb(0x38D6FF, 1.0)
    };
    let cyan = base_cyan;
    let magenta = ColorRgba::hex_rgb(0xFF4FD8, 1.0);
    let blush_pink = ColorRgba::hex_rgb(0xFF7EB6, 1.0);

    // Smooth horizontal flip (-1.0 <-> +1.0) without collapsing to exact 0
    let flip_x = if pose.facing_smooth.abs() < 0.08 {
        if pose.facing_smooth < 0.0 { -0.08 } else { 0.08 }
    } else {
        pose.facing_smooth
    };

    unsafe {
        let ctx = &surface.d2d_ctx;
        ctx.BeginDraw();
        ctx.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
        let p = WidgetPainter {
            ctx,
            dwrite: &gpu.dwrite_factory,
            tokens: &tokens,
        };

        // Pivot = feet centre. Build scale · rotate · translate (row-vector convention).
        let px = win_w * 0.5;
        let py = win_h - 7.0;
        let th = pose.tilt_deg.to_radians();
        let (sn, cs) = th.sin_cos();
        let sxf = pose.scale_x * flip_x;
        let sy = pose.scale_y;
        let m11 = sxf * cs;
        let m12 = sxf * sn;
        let m21 = -sy * sn;
        let m22 = sy * cs;
        let m31 = px - (px * m11 + py * m21);
        let m32 = py - (px * m12 + py * m22) + pose.bob_y;
        ctx.SetTransform(&Matrix3x2 {
            M11: m11,
            M12: m12,
            M21: m21,
            M22: m22,
            M31: m31,
            M32: m32,
        });

        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.52;

        // 1. Soft cyan/magenta glass-glow pulse behind body.
        for (i, k) in [0.64f32, 0.52, 0.40, 0.29].iter().enumerate() {
            let a = (pose.glow * (0.030 + 0.012 * i as f32)).min(0.30);
            let glow_col = if pose.music_vibe > 0.3 && i % 2 == 1 {
                magenta
            } else {
                cyan
            };
            p.fill_circle(cx, cy, sprite_dip * k, glow_col.with_alpha(a));
        }

        // 1b. Charging cyan energy aura ring when laptop is plugged in.
        if pose.charging_energy > 0.15 {
            let ea = pose.charging_energy * (0.28 + 0.18 * pose.beat_pulse) * pose.opacity;
            p.stroke_circle(
                cx,
                cy,
                sprite_dip * (0.50 + 0.04 * pose.beat_pulse),
                ColorRgba::hex_rgb(0x38F2FF, ea),
                1.6,
            );
        }
        // 2. Animated Curved Glass Tail (behind sprite body).
        {
            let tail_base = (rect.x + rect.w * 0.20, rect.y + rect.h * 0.78);
            let sway = pose.tail_angle * sprite_dip * 0.14;
            let tail_ctrl = (
                rect.x - sprite_dip * 0.08 + sway * 0.4,
                rect.y + rect.h * 0.66 - sway * 0.25,
            );
            let tail_tip = (
                rect.x - sprite_dip * 0.04 + sway,
                rect.y + rect.h * 0.40 - sway.abs() * 0.15,
            );
            let w_base = (sprite_dip * 0.075).max(3.2);
            stroke_quad_bezier(
                ctx,
                tail_base,
                tail_ctrl,
                tail_tip,
                cyan.with_alpha(0.28 * pose.opacity),
                w_base * 1.9,
            );
            stroke_quad_bezier(
                ctx,
                tail_base,
                tail_ctrl,
                tail_tip,
                cyan.with_alpha(0.75 * pose.opacity),
                w_base,
            );
            stroke_quad_bezier(
                ctx,
                tail_base,
                tail_ctrl,
                tail_tip,
                ColorRgba::new(0.88, 0.99, 1.0, 0.65 * pose.opacity),
                w_base * 0.38,
            );
        }

        // 3. Back pair of 4-Paw Diagonal Gait (behind body when walking).
        let paw_alpha = pose.gait_blend * pose.opacity;
        let foot_y = rect.bottom() - sprite_dip * 0.03;
        let stride_x = sprite_dip * 0.11;
        let stride_y = sprite_dip * 0.065;
        let paw_rx = (sprite_dip * 0.082).max(4.0);
        let paw_ry = (sprite_dip * 0.052).max(2.6);
        if paw_alpha > 0.02 {
            let ph_a = pose.gait_phase;
            let ph_b = pose.gait_phase + std::f32::consts::PI;
            // Back-left (Pair B) & Back-right (Pair A)
            let bl_x = rect.x + rect.w * 0.30 + ph_b.cos() * stride_x;
            let bl_y = foot_y - ph_b.sin().max(0.0) * stride_y + 1.5;
            let br_x = rect.x + rect.w * 0.56 + ph_a.cos() * stride_x;
            let br_y = foot_y - ph_a.sin().max(0.0) * stride_y + 1.5;
            draw_glass_paw(ctx, bl_x, bl_y, paw_rx * 0.92, paw_ry * 0.92, paw_alpha, true);
            draw_glass_paw(ctx, br_x, br_y, paw_rx * 0.92, paw_ry * 0.92, paw_alpha, true);
        }

        // 4. Core Pani Glass Sprite.
        p.draw_bitmap_rgba(rect, &sprite.icon, pose.opacity);

        // 5. Front pair of 4-Paw Diagonal Gait (foreground stepping paws).
        if paw_alpha > 0.02 {
            let ph_a = pose.gait_phase;
            let ph_b = pose.gait_phase + std::f32::consts::PI;
            // Front-left (Pair A) & Front-right (Pair B)
            let fl_x = rect.x + rect.w * 0.38 + ph_a.cos() * stride_x;
            let fl_y = foot_y - ph_a.sin().max(0.0) * stride_y + 2.5;
            let fr_x = rect.x + rect.w * 0.66 + ph_b.cos() * stride_x;
            let fr_y = foot_y - ph_b.sin().max(0.0) * stride_y + 2.5;
            draw_glass_paw(ctx, fl_x, fl_y, paw_rx, paw_ry, paw_alpha, false);
            draw_glass_paw(ctx, fr_x, fr_y, paw_rx, paw_ry, paw_alpha, false);
        }

        // 6. Facial Expressions (Eye glow, Natural Blink, Happy Headpat `^ ^`, Music Vibe `◡ ◡`).
        let eye_l = (rect.x + sprite.eye_l.0 * rect.w, rect.y + sprite.eye_l.1 * rect.h);
        let eye_r = (rect.x + sprite.eye_r.0 * rect.w, rect.y + sprite.eye_r.1 * rect.h);
        let eye_w = sprite_dip * 0.085;
        let expr_override = pose.headpat_joy.max(pose.music_vibe).max(pose.blink);

        // Normal cyan eye glow (fades down when eyes are closed for happy/vibe/blink)
        if pose.eye_glow > 0.01 && expr_override < 0.85 {
            let k = 1.0 - expr_override;
            for (ex, ey) in [eye_l, eye_r] {
                let a = (pose.eye_glow * 0.22 * k).min(0.5);
                p.fill_circle(ex, ey, sprite_dip * 0.085, cyan.with_alpha(a * 0.5));
                p.fill_circle(ex, ey, sprite_dip * 0.050, cyan.with_alpha(a));
            }
        }

        // Natural idle blink or low-battery sleepy droopy eyelids (< 20% unplugged)
        let droopy = pose.low_battery * 0.72;
        if (pose.blink > 0.05 || droopy > 0.12) && pose.headpat_joy < 0.25 && pose.music_vibe < 0.25 {
            let a = pose.blink.max(droopy) * pose.opacity;
            for (ex, ey) in [eye_l, eye_r] {
                fill_ellipse(
                    ctx,
                    ex,
                    ey - eye_w * 0.15 * droopy,
                    eye_w * 0.95,
                    eye_w * 0.85 * a,
                    ColorRgba::new(0.05, 0.11, 0.18, 0.88 * a),
                );
                stroke_quad_bezier(
                    ctx,
                    (ex - eye_w * 0.72, ey + eye_w * 0.10),
                    (ex, ey + eye_w * 0.25),
                    (ex + eye_w * 0.72, ey + eye_w * 0.10),
                    cyan.with_alpha(0.85 * a),
                    (sprite_dip * 0.026).max(1.4),
                );
            }
        }

        // Headpat Happy Expression: glowing `^ ^` eyes + rosy/cyan glass cheek blush + relaxed ears
        if pose.headpat_joy > 0.05 {
            let a = pose.headpat_joy * pose.opacity;
            let sw = (sprite_dip * 0.036).max(1.8);
            for (ex, ey) in [eye_l, eye_r] {
                // Soft dark glass mask over resting eyes
                fill_ellipse(
                    ctx,
                    ex,
                    ey,
                    eye_w * 0.95,
                    eye_w * 0.88,
                    ColorRgba::new(0.05, 0.12, 0.20, 0.86 * a),
                );
                // Bright cyan happy `^` eye arc + glow
                let p0 = (ex - eye_w * 0.72, ey + eye_w * 0.20);
                let p1 = (ex, ey - eye_w * 0.62);
                let p2 = (ex + eye_w * 0.72, ey + eye_w * 0.20);
                stroke_quad_bezier(ctx, p0, p1, p2, cyan.with_alpha(0.38 * a), sw * 2.4);
                stroke_quad_bezier(
                    ctx,
                    p0,
                    p1,
                    p2,
                    ColorRgba::hex_rgb(0x8CF4FF, 1.0).with_alpha(0.98 * a),
                    sw,
                );
            }
            // Rosy pink-cyan glass cheek blush ovals
            let blush_y = (eye_l.1 + eye_r.1) * 0.5 + sprite_dip * 0.095;
            fill_ellipse(
                ctx,
                eye_l.0 - sprite_dip * 0.045,
                blush_y,
                sprite_dip * 0.068,
                sprite_dip * 0.038,
                blush_pink.with_alpha(0.55 * a),
            );
            fill_ellipse(
                ctx,
                eye_r.0 + sprite_dip * 0.045,
                blush_y,
                sprite_dip * 0.068,
                sprite_dip * 0.038,
                blush_pink.with_alpha(0.55 * a),
            );
            // Tiny happy cat mouth `w` glow
            let mx = (eye_l.0 + eye_r.0) * 0.5;
            let my = blush_y - sprite_dip * 0.015;
            stroke_quad_bezier(
                ctx,
                (mx - sprite_dip * 0.045, my),
                (mx, my + sprite_dip * 0.045),
                (mx + sprite_dip * 0.045, my),
                ColorRgba::hex_rgb(0x9EF7FF, 1.0).with_alpha(0.85 * a),
                (sprite_dip * 0.024).max(1.3),
            );
        }

        // 7. Music Vibe Mode (SMTC Playing): Neon Cyan-Magenta Headphones + Glowing Collar + `◡ ◡` Vibe Eyes
        if pose.music_vibe > 0.05 {
            let mv = pose.music_vibe * pose.opacity;
            let beat = pose.beat_pulse;
            let sw = (sprite_dip * 0.034).max(1.7);

            // Enjoying-music relaxed eyes `◡ ◡` (unless currently being petted)
            if pose.headpat_joy < 0.35 {
                let ea = mv * (1.0 - pose.headpat_joy * 2.5).max(0.0);
                for (ex, ey) in [eye_l, eye_r] {
                    fill_ellipse(
                        ctx,
                        ex,
                        ey,
                        eye_w * 0.95,
                        eye_w * 0.85,
                        ColorRgba::new(0.05, 0.11, 0.19, 0.84 * ea),
                    );
                    let p0 = (ex - eye_w * 0.68, ey - eye_w * 0.10);
                    let p1 = (ex, ey + eye_w * 0.58);
                    let p2 = (ex + eye_w * 0.68, ey - eye_w * 0.10);
                    stroke_quad_bezier(ctx, p0, p1, p2, cyan.with_alpha(0.36 * ea), sw * 2.3);
                    stroke_quad_bezier(
                        ctx,
                        p0,
                        p1,
                        p2,
                        ColorRgba::hex_rgb(0x96F6FF, 1.0).with_alpha(0.96 * ea),
                        sw,
                    );
                }
                // Little vibing smile
                let mx = (eye_l.0 + eye_r.0) * 0.5;
                let my = (eye_l.1 + eye_r.1) * 0.5 + sprite_dip * 0.095;
                stroke_quad_bezier(
                    ctx,
                    (mx - sprite_dip * 0.04, my - sprite_dip * 0.01),
                    (mx, my + sprite_dip * 0.04),
                    (mx + sprite_dip * 0.04, my - sprite_dip * 0.01),
                    magenta.with_alpha(0.85 * ea),
                    (sprite_dip * 0.022).max(1.2),
                );
            }

            // Glowing Glass Collar / Scarf at neck
            let neck_y = rect.y + rect.h * 0.65;
            let collar_l = (rect.x + rect.w * 0.31, neck_y);
            let collar_mid = (cx, neck_y + sprite_dip * 0.075);
            let collar_r = (rect.x + rect.w * 0.69, neck_y);
            let cw = (sprite_dip * 0.048).max(2.4);
            stroke_quad_bezier(
                ctx,
                collar_l,
                collar_mid,
                collar_r,
                magenta.with_alpha((0.28 + 0.18 * beat) * mv),
                cw * 2.0,
            );
            stroke_quad_bezier(
                ctx,
                collar_l,
                collar_mid,
                collar_r,
                cyan.with_alpha(0.85 * mv),
                cw,
            );
            // Tiny glowing cyan-magenta bell gem in center of collar
            let gem_y = neck_y + sprite_dip * 0.055;
            p.fill_circle(cx, gem_y, sprite_dip * (0.048 + 0.014 * beat), magenta.with_alpha(0.45 * mv));
            p.fill_circle(cx, gem_y, sprite_dip * 0.032, ColorRgba::hex_rgb(0x9EF7FF, 1.0).with_alpha(0.95 * mv));

            // Neon Cyan-Magenta Glass Headphones!
            let ear_y = rect.y + rect.h * 0.35;
            let ear_lx = rect.x + rect.w * 0.16;
            let ear_rx = rect.x + rect.w * 0.84;
            let band_top = (cx, rect.y - sprite_dip * 0.06);
            let band_w = (sprite_dip * 0.058).max(2.8);

            // Headband outer neon glow + dark glass body + cyan highlight
            stroke_quad_bezier(
                ctx,
                (ear_lx, ear_y),
                band_top,
                (ear_rx, ear_y),
                cyan.with_alpha((0.30 + 0.22 * beat) * mv),
                band_w * 2.2,
            );
            stroke_quad_bezier(
                ctx,
                (ear_lx, ear_y),
                band_top,
                (ear_rx, ear_y),
                ColorRgba::new(0.08, 0.14, 0.24, 0.92 * mv),
                band_w * 1.15,
            );
            stroke_quad_bezier(
                ctx,
                (ear_lx, ear_y),
                band_top,
                (ear_rx, ear_y),
                cyan.with_alpha(0.92 * mv),
                band_w * 0.52,
            );

            // Left & Right Neon Earcups pulsing with 120 BPM beat
            let cup_rx = (sprite_dip * 0.078).max(4.0);
            let cup_ry = (sprite_dip * 0.125).max(6.2);
            for (ex, is_left) in [(ear_lx, true), (ear_rx, false)] {
                let cup_accent = if is_left { cyan } else { magenta };
                let cup_ring = if is_left { magenta } else { cyan };
                // Beat-reactive neon halo
                fill_ellipse(
                    ctx,
                    ex,
                    ear_y,
                    cup_rx * (1.55 + 0.35 * beat),
                    cup_ry * (1.35 + 0.25 * beat),
                    cup_accent.with_alpha((0.28 + 0.26 * beat) * mv),
                );
                // Dark glass earcup shell
                fill_ellipse(
                    ctx,
                    ex,
                    ear_y,
                    cup_rx,
                    cup_ry,
                    ColorRgba::new(0.07, 0.10, 0.18, 0.94 * mv),
                );
                // Glowing neon rim
                stroke_ellipse(
                    ctx,
                    ex,
                    ear_y,
                    cup_rx,
                    cup_ry,
                    cup_accent.with_alpha(0.96 * mv),
                    (sprite_dip * 0.026).max(1.5),
                );
                // Inner beat LED ring
                stroke_ellipse(
                    ctx,
                    ex,
                    ear_y,
                    cup_rx * 0.52,
                    cup_ry * 0.52,
                    cup_ring.with_alpha((0.65 + 0.35 * beat) * mv),
                    (sprite_dip * 0.020).max(1.2),
                );
            }
        }

        // 8. Particles & Hydration Speech Bubble live in window space (no sprite transform).
        ctx.SetTransform(&Matrix3x2::identity());
        if pose.hydration_bubble {
            let bw = (win_w - 12.0).min(252.0);
            let bh = 38.0;
            let bx = (win_w - bw) * 0.5;
            let by = 6.0;
            let br = RectF::new(bx, by, bw, bh);
            p.fill_rounded_rect(
                br,
                14.0,
                ColorRgba::new(11.0 / 255.0, 16.0 / 255.0, 26.0 / 255.0, 0.92),
            );
            p.stroke_rounded_rect(br, 14.0, cyan.with_alpha(0.75), 1.2);
            p.draw_text(
                "Waktunya minum air & istirahat sejenak",
                RectF::new(bx + 8.0, by + 3.0, bw - 16.0, 18.0),
                10.0,
                true,
                0,
                ColorRgba::hex_rgb(0xE8FAFF, 0.98),
            );
            p.draw_text_regular(
                "Klik Pani untuk menutup",
                RectF::new(bx + 8.0, by + 20.0, bw - 16.0, 14.0),
                8.8,
                0,
                cyan.with_alpha(0.85),
            );
        }
        for pt in particles {
            let life_t = (pt.life / pt.max_life).clamp(0.0, 1.0);
            let fade = (life_t * 2.2).min(1.0);
            match pt.kind {
                ParticleKind::Note => {
                    p.draw_text(
                        "\u{266A}",
                        RectF::new(pt.x - 10.0, pt.y - 10.0, 20.0, 20.0),
                        pt.size,
                        true,
                        0,
                        cyan.with_alpha(0.95 * fade),
                    );
                }
                ParticleKind::DoubleNote => {
                    p.draw_text(
                        "\u{266B}",
                        RectF::new(pt.x - 11.0, pt.y - 11.0, 22.0, 22.0),
                        pt.size,
                        true,
                        0,
                        magenta.with_alpha(0.92 * fade),
                    );
                }
                ParticleKind::Heart => {
                    p.draw_text(
                        "\u{2665}",
                        RectF::new(pt.x - 10.0, pt.y - 10.0, 20.0, 20.0),
                        pt.size,
                        true,
                        0,
                        blush_pink.with_alpha(0.95 * fade),
                    );
                }
                ParticleKind::Zzz => {
                    p.draw_text(
                        "z",
                        RectF::new(pt.x - 8.0, pt.y - 8.0, 16.0, 16.0),
                        pt.size,
                        true,
                        0,
                        ColorRgba::new(0.80, 0.95, 1.0, 0.85 * fade),
                    );
                }
                ParticleKind::Star => {
                    let r = pt.size * (0.6 + 0.4 * life_t);
                    let c = ColorRgba::new(0.75, 0.97, 1.0, 0.95 * fade);
                    let (x, y) = (pt.x, pt.y);
                    p.fill_polygon(
                        &[
                            (x, y - r),
                            (x + r * 0.28, y - r * 0.28),
                            (x + r, y),
                            (x + r * 0.28, y + r * 0.28),
                            (x, y + r),
                            (x - r * 0.28, y + r * 0.28),
                            (x - r, y),
                            (x - r * 0.28, y - r * 0.28),
                        ],
                        c,
                    );
                }
            }
        }

        let _ = ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}
