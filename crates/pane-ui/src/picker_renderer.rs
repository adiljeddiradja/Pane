use pane_core::{ColorRgba, DockState, RectF, ThemeTokens, WidgetCategory};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use pane_widgets::{all_widgets, WidgetEngine};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const PICKER_W: f32 = 820.0;
pub const PICKER_H: f32 = 520.0;
const SIDEBAR_W: f32 = 190.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerHit {
    None,
    CloseButton,
    CategoryAll,
    Category(WidgetCategory),
    AddWidget(String),
}

pub fn filtered_widget_ids(state: &DockState) -> Vec<&'static str> {
    let q = state.picker_search.to_ascii_lowercase();
    all_widgets()
        .iter()
        .filter(|m| {
            let cat_ok = state.picker_category.map(|c| c == m.category).unwrap_or(true);
            let q_ok = q.is_empty()
                || m.name.to_ascii_lowercase().contains(&q)
                || m.description.to_ascii_lowercase().contains(&q);
            cat_ok && q_ok
        })
        .map(|m| m.id)
        .collect()
}

pub fn render_picker(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    engine: &WidgetEngine,
    scroll_y: f32,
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

        let painter = WidgetPainter {
            ctx: &surface.d2d_ctx,
            dwrite: &gpu.dwrite_factory,
            tokens: &tokens,
        };

        // Main rounded dark modal container
        let outer = RectF::new(0.0, 0.0, PICKER_W, PICKER_H);
        painter.fill_rounded_rect(outer, 12.0, ColorRgba::hex_rgb(0x141720, 0.58));
        painter.stroke_rounded_rect(
            RectF::new(0.5, 0.5, PICKER_W - 1.0, PICKER_H - 1.0),
            16.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.14),
            1.0,
        );

        // Sidebar divider
        painter.draw_line(
            SIDEBAR_W,
            12.0,
            SIDEBAR_W,
            PICKER_H - 12.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.08),
            1.0,
        );

        // Search box
        let search_r = RectF::new(14.0, 16.0, SIDEBAR_W - 28.0, 30.0);
        painter.fill_rounded_rect(search_r, 8.0, ColorRgba::hex_rgb(0x1B202A, 0.95));
        let search_txt = if state.picker_search.is_empty() {
            "⌕  Search widgets"
        } else {
            &state.picker_search
        };
        painter.draw_text_regular(
            search_txt,
            RectF::new(search_r.x + 10.0, search_r.y, search_r.w - 16.0, search_r.h),
            12.0,
            -1,
            ColorRgba::hex_rgb(0x94A3B8, 0.90),
        );

        // "All Widgets" button
        let all_r = RectF::new(14.0, 56.0, SIDEBAR_W - 28.0, 30.0);
        if state.picker_category.is_none() {
            painter.fill_rounded_rect(all_r, 8.0, tokens.accent_blue);
        }
        painter.draw_text(
            "All Widgets",
            RectF::new(all_r.x + 12.0, all_r.y, all_r.w - 16.0, all_r.h),
            12.5,
            true,
            -1,
            ColorRgba::hex_rgb(0xFFFFFF, 0.96),
        );

        // 12 Category tabs
        for (i, &cat) in WidgetCategory::ALL.iter().enumerate() {
            let cy = 92.0 + (i as f32) * 33.0;
            let cr = RectF::new(14.0, cy, SIDEBAR_W - 28.0, 28.0);
            if state.picker_category == Some(cat) {
                painter.fill_rounded_rect(cr, 8.0, tokens.accent_blue);
            }
            painter.draw_text_regular(
                &format!("{}  {}", cat.icon_glyph(), cat.display_name()),
                RectF::new(cr.x + 10.0, cr.y, cr.w - 14.0, cr.h),
                12.0,
                -1,
                ColorRgba::hex_rgb(0xE2E8F0, 0.92),
            );
        }

        // Header: "All Widgets [85] · N in bar" + Close X
        let heading = state
            .picker_category
            .map(|c| c.display_name())
            .unwrap_or("All Widgets");
        painter.draw_text(
            heading,
            RectF::new(SIDEBAR_W + 22.0, 16.0, 180.0, 28.0),
            17.0,
            true,
            -1,
            ColorRgba::hex_rgb(0xFFFFFF, 0.98),
        );
        let badge_r = RectF::new(SIDEBAR_W + 178.0, 20.0, 32.0, 20.0);
        painter.fill_rounded_rect(badge_r, 6.0, ColorRgba::hex_rgb(0x262D3B, 0.95));
        painter.draw_text(
            &format!("{}", all_widgets().len()),
            badge_r,
            11.0,
            true,
            0,
            ColorRgba::hex_rgb(0xCBD5E1, 0.95),
        );
        painter.draw_text_regular(
            &format!("{} in bar  (click tile to add)", state.config.dock_widgets.len()),
            RectF::new(SIDEBAR_W + 220.0, 18.0, 260.0, 24.0),
            12.0,
            -1,
            ColorRgba::hex_rgb(0x94A3B8, 0.85),
        );

        let close_r = RectF::new(PICKER_W - 42.0, 16.0, 26.0, 26.0);
        painter.fill_circle(
            close_r.x + 13.0,
            close_r.y + 13.0,
            13.0,
            ColorRgba::hex_rgb(0x232936, 0.95),
        );
        painter.draw_text("×", close_r, 15.0, true, 0, ColorRgba::hex_rgb(0xE2E8F0, 0.95));

        // Live preview grid (3 columns)
        let ids = filtered_widget_ids(state);
        let cols = 3usize;
        let card_w = 186.0;
        let card_h = 54.0;
        let gap_x = 14.0;
        let gap_y = 26.0;
        let start_x = SIDEBAR_W + 22.0;
        let start_y = 64.0 - scroll_y;

        for (idx, wid) in ids.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let x = start_x + (col as f32) * (card_w + gap_x);
            let y = start_y + (row as f32) * (card_h + gap_y);
            if y + card_h < 54.0 || y > PICKER_H - 10.0 {
                continue;
            }
            let r = RectF::new(x, y, card_w, card_h);
            let model = engine.build_render_model(wid, state);
            painter.draw_widget(r, &model, false, &state.apps, &state.layout, &pane_core::HitTarget::None);
            if let Some(meta) = pane_widgets::find_widget_meta(wid) {
                painter.draw_text_regular(
                    meta.name,
                    RectF::new(x, y + card_h + 2.0, card_w, 16.0),
                    10.5,
                    0,
                    ColorRgba::hex_rgb(0x94A3B8, 0.90),
                );
            }
        }

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

pub fn picker_hit_test(state: &DockState, px: f32, py: f32, scroll_y: f32) -> PickerHit {
    let close_r = RectF::new(PICKER_W - 42.0, 16.0, 26.0, 26.0);
    if close_r.contains(px, py) {
        return PickerHit::CloseButton;
    }
    let all_r = RectF::new(14.0, 56.0, SIDEBAR_W - 28.0, 30.0);
    if all_r.contains(px, py) {
        return PickerHit::CategoryAll;
    }
    for (i, &cat) in WidgetCategory::ALL.iter().enumerate() {
        let cy = 92.0 + (i as f32) * 33.0;
        if RectF::new(14.0, cy, SIDEBAR_W - 28.0, 28.0).contains(px, py) {
            return PickerHit::Category(cat);
        }
    }

    let ids = filtered_widget_ids(state);
    let cols = 3usize;
    let card_w = 186.0;
    let card_h = 54.0;
    let gap_x = 14.0;
    let gap_y = 26.0;
    let start_x = SIDEBAR_W + 22.0;
    let start_y = 64.0 - scroll_y;
    for (idx, wid) in ids.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = start_x + (col as f32) * (card_w + gap_x);
        let y = start_y + (row as f32) * (card_h + gap_y);
        if RectF::new(x, y, card_w, card_h + 18.0).contains(px, py) {
            return PickerHit::AddWidget((*wid).to_string());
        }
    }

    PickerHit::None
}
