use pane_core::{ColorRgba, DockState, DragPayload, HitTarget, RectF, ThemeTokens};
use pane_render::{DCompSurface, GlassPipeline, GpuDevice, WidgetPainter};
use pane_widgets::WidgetEngine;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

#[allow(clippy::too_many_arguments)]
pub fn render_dock(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    glass: Option<&GlassPipeline>,
    backdrop_tex: Option<&ID3D11Texture2D>,
    state: &DockState,
    engine: &WidgetEngine,
    dpi_scale: f32,
) {
    let mut tokens = ThemeTokens::resolve(state.config.theme, state.config.size);
    tokens.dock_bg.a = state.config.glass_opacity.clamp(0.20, 0.85);
    let slide = state.animations.dock_slide.value.clamp(0.0, 1.0);
    let mag_scales = state.animations.mag_scales();
    let app_bounces = state.animations.app_bounce_offsets();
    let app_scales = state.animations.app_presence_scales();

    let mut used_shader = false;
    if slide < 0.995 && state.config.theme.uses_backdrop_shader() {
        if let (Some(pipe), Some(rtv), Some(tex)) = (glass, &surface.d3d_rtv, backdrop_tex) {
            let dy = slide * (tokens.dock_height + 14.0);
            let shifted_cap = RectF::new(
                state.layout.capsule_rect.x,
                state.layout.capsule_rect.y + dy,
                state.layout.capsule_rect.w,
                state.layout.capsule_rect.h,
            );
            pipe.render_backdrop(
                gpu,
                rtv,
                tex,
                surface.width,
                surface.height,
                dpi_scale,
                shifted_cap,
                state.config.theme,
                &tokens,
            );
            used_shader = true;
        }
    }

    unsafe {
        surface.d2d_ctx.BeginDraw();
        if !used_shader {
            surface.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }

        let painter = WidgetPainter {
            ctx: &surface.d2d_ctx,
            dwrite: &gpu.dwrite_factory,
            tokens: &tokens,
        };

        // Subtle glass grab-bar (120px x 3px) at bottom edge when auto-hidden
        if slide > 0.25 {
            let alpha = ((slide - 0.25) / 0.75).clamp(0.0, 1.0);
            let gw = 120.0;
            let gh = 3.0;
            let gx = (state.layout.window_w - gw) * 0.5;
            let gy = state.layout.total_height - gh - 2.0;
            painter.fill_rounded_rect(
                RectF::new(gx, gy, gw, gh),
                1.5,
                ColorRgba::new(1.0, 1.0, 1.0, 0.42 * alpha),
            );
        }

        if slide < 0.995 {
            let dy = slide * (tokens.dock_height + 14.0);
            surface.d2d_ctx.SetTransform(&Matrix3x2::translation(0.0, dy));

            let cap = state.layout.capsule_rect;
            let radius = tokens.corner_radius;
            if !used_shader {
                // Rich 3D glass depth gradient fallback when shader/backdrop isn't active
                let top_bg = ColorRgba::new(
                    (tokens.dock_bg.r + 0.08).min(1.0),
                    (tokens.dock_bg.g + 0.09).min(1.0),
                    (tokens.dock_bg.b + 0.11).min(1.0),
                    (tokens.dock_bg.a * 0.95).clamp(0.24, 0.85),
                );
                let bot_bg = ColorRgba::new(
                    tokens.dock_bg.r * 0.65,
                    tokens.dock_bg.g * 0.65,
                    tokens.dock_bg.b * 0.70,
                    (tokens.dock_bg.a * 1.15).clamp(0.32, 0.92),
                );
                painter.fill_rounded_rect_vgrad(cap, radius, top_bg, bot_bg);
                // Delicate single Fresnel rim (tinted with Chameleon Glass wallpaper accent when enabled)
                let rim_top = if state.config.adaptive_wallpaper_tint {
                    state
                        .wallpaper_accent
                        .map(|c| c.with_alpha(0.50))
                        .unwrap_or(ColorRgba::new(1.0, 1.0, 1.0, 0.22))
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.22)
                };
                painter.stroke_rounded_rect_vgrad(
                    RectF::new(cap.x + 0.5, cap.y + 0.5, cap.w - 1.0, cap.h - 1.0),
                    radius,
                    rim_top,
                    ColorRgba::new(1.0, 1.0, 1.0, 0.07),
                    0.85,
                );
            }

            let show_edit = state.edit_mode || state.customizer_open;
            for slot in &state.layout.slots {
                let hov_t = state
                    .animations
                    .widget_hover
                    .get(slot.index)
                    .map(|s| s.value.clamp(0.0, 1.0))
                    .unwrap_or(0.0);
                let hovered = hov_t > 0.15;

                // Micro-scale (up to 1.03x) around widget centre for non-app widgets
                let b = if slot.widget_id != "apps.dock_bar" && hov_t > 0.01 {
                    let s = 1.0 + 0.03 * hov_t;
                    let nw = slot.bounds.w * s;
                    let nh = slot.bounds.h * s;
                    RectF::new(
                        slot.bounds.x - (nw - slot.bounds.w) * 0.5,
                        slot.bounds.y - (nh - slot.bounds.h) * 0.5,
                        nw,
                        nh,
                    )
                } else {
                    slot.bounds
                };

                let model = engine.build_render_model(&slot.widget_id, state);
                painter.draw_widget(
                    b,
                    &model,
                    hovered,
                    &state.apps,
                    &state.layout,
                    &state.hover_target,
                    &mag_scales,
                    &app_bounces,
                    &app_scales,
                );

                // Soft pill highlight overlay on hover (rgba(255,255,255,0.12))
                if slot.widget_id != "apps.dock_bar" && hov_t > 0.02 {
                    painter.fill_rounded_rect(
                        b,
                        tokens.card_radius,
                        ColorRgba::new(1.0, 1.0, 1.0, 0.12 * hov_t),
                    );
                }

                if show_edit && slot.widget_id != "apps.dock_bar" {
                    let rb = slot.remove_badge;
                    let cx = rb.x + rb.w * 0.5;
                    let cy = rb.y + rb.h * 0.5;
                    painter.fill_circle(cx, cy, rb.w * 0.5, ColorRgba::hex_rgb(0xFF3B30, 1.0));
                    painter.draw_line(
                        cx - 3.5,
                        cy,
                        cx + 3.5,
                        cy,
                        ColorRgba::hex_rgb(0xFFFFFF, 0.98),
                        1.8,
                    );
                }
            }

            // System Tray Overflow chevron (`^`) button
            if let Some(tb) = state.layout.tray_overflow_btn {
                let is_hov = matches!(state.hover_target, HitTarget::TrayOverflow);
                let is_open = matches!(state.active_popover, Some(pane_core::PopoverKind::TrayOverflow));
                painter.fill_rounded_rect(
                    tb,
                    tb.h * 0.5,
                    if is_open {
                        ColorRgba::hex_rgb(0x0A84FF, 0.85)
                    } else if is_hov {
                        tokens.card_bg_hover
                    } else {
                        tokens.card_bg
                    },
                );
                let cx = tb.x + tb.w * 0.5;
                let cy = tb.y + tb.h * 0.5;
                let fg = ColorRgba::hex_rgb(0xFFFFFF, 0.92);
                painter.draw_line(cx - 4.2, cy + 2.0, cx, cy - 2.4, fg, 1.5);
                painter.draw_line(cx, cy - 2.4, cx + 4.2, cy + 2.0, fg, 1.5);
            }

            // Liquid Glass Control Panel button (macOS Control Center dual-slider icon)
            if let Some(cb) = state.layout.control_panel_btn {
                let is_hov = matches!(state.hover_target, HitTarget::ControlPanelButton);
                let is_open = matches!(state.active_popover, Some(pane_core::PopoverKind::ControlPanel));
                painter.fill_rounded_rect(
                    cb,
                    cb.h * 0.5,
                    if is_open {
                        ColorRgba::hex_rgb(0x0A84FF, 0.85)
                    } else if is_hov {
                        tokens.card_bg_hover
                    } else {
                        tokens.card_bg
                    },
                );
                let cx = cb.x + cb.w * 0.5;
                let cy = cb.y + cb.h * 0.5;
                let fg = ColorRgba::hex_rgb(0xFFFFFF, 0.95);
                // Top toggle pill (dot on right)
                painter.stroke_rounded_rect(RectF::new(cx - 6.5, cy - 5.5, 13.0, 4.5), 2.2, fg.with_alpha(0.85), 1.1);
                painter.fill_circle(cx + 3.8, cy - 3.25, 1.8, fg);
                // Bottom toggle pill (dot on left)
                painter.stroke_rounded_rect(RectF::new(cx - 6.5, cy + 1.0, 13.0, 4.5), 2.2, fg.with_alpha(0.85), 1.1);
                painter.fill_circle(cx - 3.8, cy + 3.25, 1.8, fg);
            }

            // Customize gear
            if let Some(gb) = state.layout.customize_btn {
                let is_hov = matches!(state.hover_target, HitTarget::CustomizeButton);
                painter.fill_rounded_rect(
                    gb,
                    gb.h * 0.5,
                    if is_hov || state.customizer_open {
                        tokens.card_bg_hover
                    } else {
                        tokens.card_bg
                    },
                );
                painter.draw_ios_gear(gb.x + gb.w * 0.5, gb.y + gb.h * 0.5, 6.2, tokens.text_primary);
            }

            if let Some(drag) = &state.drag {
                if matches!(drag.payload, DragPayload::DockWidget(_)) {
                    let drop_idx = state.layout.drop_index_for_x(drag.current_x);
                    let line_x = if let Some(s) = state.layout.slots.get(drop_idx) {
                        s.bounds.x - tokens.item_gap * 0.5
                    } else {
                        cap.right() - 36.0
                    };
                    painter.draw_line(
                        line_x,
                        cap.y + 6.0,
                        line_x,
                        cap.bottom() - 6.0,
                        ColorRgba::hex_rgb(0x0A84FF, 1.0),
                        2.5,
                    );
                }
            }

            surface.d2d_ctx.SetTransform(&Matrix3x2::identity());
        }

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }

    surface.present(gpu);
}
