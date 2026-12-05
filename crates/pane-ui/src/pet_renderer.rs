use pane_core::{ColorRgba, DockState, Particle, ParticleKind, PetPose, PetSprite, RectF, ThemeTokens};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

/// Window edge (DIP) for a given sprite size: leaves headroom above for hops & particles.
pub fn pet_window_dip(sprite_dip: f32) -> f32 {
    (sprite_dip * 2.0).round()
}

/// Sprite rect inside the pet window (feet rest 4 DIP above the bottom edge).
pub fn pet_sprite_rect(sprite_dip: f32) -> RectF {
    let win = pet_window_dip(sprite_dip);
    RectF::new((win - sprite_dip) * 0.5, win - 4.0 - sprite_dip, sprite_dip, sprite_dip)
}

#[allow(clippy::too_many_arguments)]
pub fn render_pet(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    sprite: &PetSprite,
    sprite_dip: f32,
    pose: &PetPose,
    facing: f32,
    particles: &[Particle],
) {
    let tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    let win = pet_window_dip(sprite_dip);
    let rect = pet_sprite_rect(sprite_dip);
    let cyan = ColorRgba::hex_rgb(0x38D6FF, 1.0);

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

        // Pivot = feet centre. Build scale · rotate · translate (row-vector convention).
        let px = win * 0.5;
        let py = win - 4.0;
        let th = pose.tilt_deg.to_radians();
        let (sn, cs) = th.sin_cos();
        let sxf = pose.scale_x * facing;
        let sy = pose.scale_y;
        let m11 = sxf * cs;
        let m12 = sxf * sn;
        let m21 = -sy * sn;
        let m22 = sy * cs;
        let m31 = px - (px * m11 + py * m21);
        let m32 = py - (px * m12 + py * m22) + pose.bob_y;
        surface.d2d_ctx.SetTransform(&Matrix3x2 {
            M11: m11,
            M12: m12,
            M21: m21,
            M22: m22,
            M31: m31,
            M32: m32,
        });

        // Soft cyan glass-glow pulse behind the body.
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.52;
        for (i, k) in [0.64f32, 0.52, 0.40, 0.29].iter().enumerate() {
            let a = (pose.glow * (0.030 + 0.012 * i as f32)).min(0.30);
            p.fill_circle(cx, cy, sprite_dip * k, cyan.with_alpha(a));
        }

        // Sprite.
        p.draw_bitmap_rgba(rect, &sprite.icon, pose.opacity);

        // Eye glow (same transform so it follows tilt / flip).
        if pose.eye_glow > 0.01 {
            for (ex, ey) in [sprite.eye_l, sprite.eye_r] {
                let ex = rect.x + ex * rect.w;
                let ey = rect.y + ey * rect.h;
                let a = (pose.eye_glow * 0.22).min(0.5);
                p.fill_circle(ex, ey, sprite_dip * 0.085, cyan.with_alpha(a * 0.5));
                p.fill_circle(ex, ey, sprite_dip * 0.050, cyan.with_alpha(a));
            }
        }

        // Particles live in window space (no sprite transform).
        surface.d2d_ctx.SetTransform(&Matrix3x2::identity());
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
                ParticleKind::Heart => {
                    p.draw_text(
                        "\u{2665}",
                        RectF::new(pt.x - 10.0, pt.y - 10.0, 20.0, 20.0),
                        pt.size,
                        true,
                        0,
                        ColorRgba::hex_rgb(0x7DE8FF, 1.0).with_alpha(0.95 * fade),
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

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}
