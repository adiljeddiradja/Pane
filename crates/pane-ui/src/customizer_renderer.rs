use pane_core::{
    ColorRgba, DesktopWidgetKind, DesktopWidgetsConfig, DockSize, DockState, RectF, TaskbarMode,
    ThemeTokens,
};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use pane_widgets::{all_widgets, find_widget_meta};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const CUSTOMIZER_W: f32 = 760.0;
pub const CUSTOMIZER_H: f32 = 520.0;

pub const CITIES: &[(&str, f64, f64)] = &[
    ("Jakarta", -6.2088, 106.8456),
    ("Bandung", -6.9175, 107.6191),
    ("Surabaya", -7.2575, 112.7521),
    ("Singapore", 1.3521, 103.8198),
    ("Tokyo", 35.6762, 139.6503),
    ("San Francisco", 37.7749, -122.4194),
];

#[derive(Debug, Clone, PartialEq)]
pub enum CustomizerHit {
    None,
    Close,
    ToggleWidget(String),
    MoveLeft(usize),
    MoveRight(usize),
    RemoveActive(usize),
    SetSize(DockSize),
    SetOpacity(f32),
    SetCity(usize),
    SetTaskbarMode(TaskbarMode),
    ToggleAutoHide,
    ToggleIsland,
    ToggleStartup,
    SelectTab(u8), // 0 = Dock & Island, 1 = Desktop Widgets
    ToggleDesktopWidget(DesktopWidgetKind),
    ToggleDesktopSnap,
    ToggleDesktopZen,
    ResetDesktopLayout,
}

pub fn render_customizer(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    desktop_cfg: &DesktopWidgetsConfig,
    active_tab: u8,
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

        let painter = WidgetPainter {
            ctx: &surface.d2d_ctx,
            dwrite: &gpu.dwrite_factory,
            tokens: &tokens,
        };

        painter.fill_rounded_rect(
            RectF::new(0.0, 0.0, CUSTOMIZER_W, CUSTOMIZER_H),
            16.0,
            ColorRgba::new(18.0 / 255.0, 20.0 / 255.0, 26.0 / 255.0, 0.78),
        );
        painter.stroke_rounded_rect(
            RectF::new(0.5, 0.5, CUSTOMIZER_W - 1.0, CUSTOMIZER_H - 1.0),
            16.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.20),
            1.0,
        );

        painter.draw_text("Customize Pane", RectF::new(20.0, 14.0, 170.0, 28.0), 17.0, true, -1, white);

        // 2-tab switcher: Dock & Island | Desktop Widgets
        let tab0 = RectF::new(200.0, 14.0, 132.0, 28.0);
        let tab1 = RectF::new(340.0, 14.0, 148.0, 28.0);
        painter.fill_rounded_rect(
            tab0,
            8.0,
            if active_tab == 0 { tokens.accent_blue } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
        );
        painter.fill_rounded_rect(
            tab1,
            8.0,
            if active_tab == 1 { tokens.accent_blue } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
        );
        painter.draw_text("Dock & Island", tab0, 11.5, true, 0, white);
        painter.draw_text("Desktop Widgets", tab1, 11.5, true, 0, white);

        let startup_r = RectF::new(CUSTOMIZER_W - 186.0, 14.0, 134.0, 28.0);
        painter.fill_rounded_rect(
            startup_r,
            8.0,
            if state.config.launch_at_startup {
                ColorRgba::hex_rgb(0x30D158, 0.82)
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.10)
            },
        );
        painter.draw_text(
            if state.config.launch_at_startup {
                "Auto-Start: ON"
            } else {
                "Auto-Start: OFF"
            },
            startup_r,
            11.0,
            true,
            0,
            white,
        );

        let close_r = RectF::new(CUSTOMIZER_W - 40.0, 14.0, 26.0, 26.0);
        painter.fill_circle(
            close_r.x + 13.0,
            close_r.y + 13.0,
            13.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.12),
        );
        painter.draw_text("×", close_r, 15.0, true, 0, white);

        if active_tab == 1 {
            // --- DESKTOP WIDGETS GALLERY TAB ---
            painter.draw_text_regular(
                "Rainmeter-style Floating Desktop Widgets (drag on wallpaper, right-click any widget to customize)",
                RectF::new(20.0, 52.0, CUSTOMIZER_W - 40.0, 18.0),
                11.0,
                -1,
                muted,
            );

            let cols = 2usize;
            let cw = 352.0;
            let ch = 88.0;
            for (i, kind) in DesktopWidgetKind::ALL.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let x = 20.0 + col as f32 * (cw + 16.0);
                let y = 80.0 + row as f32 * (ch + 14.0);
                let r = RectF::new(x, y, cw, ch);
                let enabled = desktop_cfg
                    .widgets
                    .iter()
                    .find(|w| w.kind == *kind)
                    .map(|w| w.enabled)
                    .unwrap_or(false);
                painter.fill_rounded_rect(
                    r,
                    12.0,
                    if enabled {
                        tokens.accent_blue.with_alpha(0.24)
                    } else {
                        ColorRgba::new(1.0, 1.0, 1.0, 0.06)
                    },
                );
                painter.stroke_rounded_rect(
                    r,
                    12.0,
                    if enabled { tokens.accent_blue } else { ColorRgba::new(1.0, 1.0, 1.0, 0.12) },
                    1.0,
                );
                painter.draw_text(kind.display_name(), RectF::new(r.x + 14.0, r.y + 12.0, r.w - 92.0, 22.0), 13.5, true, -1, white);
                painter.draw_text_regular(kind.description(), RectF::new(r.x + 14.0, r.y + 38.0, r.w - 92.0, 34.0), 10.5, -1, muted);

                let sw = RectF::new(r.right() - 68.0, r.y + 30.0, 54.0, 26.0);
                painter.fill_rounded_rect(
                    sw,
                    13.0,
                    if enabled {
                        ColorRgba::hex_rgb(0x30D158, 0.95)
                    } else {
                        ColorRgba::new(1.0, 1.0, 1.0, 0.14)
                    },
                );
                painter.draw_text(if enabled { "ON" } else { "OFF" }, sw, 10.5, true, 0, white);
            }

            // Bottom Desktop Controls: Snap-to-Grid | Zen Mode | Reset Layout
            let by = 414.0;
            let snap_r = RectF::new(20.0, by, 170.0, 32.0);
            let zen_r = RectF::new(204.0, by, 170.0, 32.0);
            let rst_r = RectF::new(CUSTOMIZER_W - 210.0, by, 190.0, 32.0);
            painter.fill_rounded_rect(
                snap_r,
                8.0,
                if desktop_cfg.snap_to_grid { tokens.accent_blue } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
            );
            painter.fill_rounded_rect(
                zen_r,
                8.0,
                if desktop_cfg.zen_mode { ColorRgba::hex_rgb(0xFF9F0A, 0.9) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
            );
            painter.fill_rounded_rect(rst_r, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
            painter.draw_text("Snap to 16px Grid", snap_r, 11.0, true, 0, white);
            painter.draw_text(if desktop_cfg.zen_mode { "Zen Mode: ON" } else { "Zen Mode: OFF" }, zen_r, 11.0, true, 0, white);
            painter.draw_text("Reset Default Layout", rst_r, 11.0, true, 0, white);

            painter.draw_text_regular(
                "Auto-saved to %APPDATA%\\pane\\desktop_widgets.json",
                RectF::new(20.0, CUSTOMIZER_H - 30.0, CUSTOMIZER_W - 40.0, 20.0),
                10.0,
                0,
                muted,
            );
            let _ = surface.d2d_ctx.EndDraw(None, None);
            surface.present(gpu);
            return;
        }

        // LEFT COLUMN: Active Dock Order (Move Left / Right / Remove)
        painter.draw_text_regular(
            "Active Dock Order (◀ / ▶ to reorder)",
            RectF::new(20.0, 50.0, 260.0, 18.0),
            11.0,
            -1,
            muted,
        );
        let mut ay = 74.0;
        for (i, placed) in state.config.dock_widgets.iter().take(10).enumerate() {
            let row = RectF::new(20.0, ay, 250.0, 28.0);
            painter.fill_rounded_rect(row, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.08));
            let title = find_widget_meta(&placed.id).map(|m| m.name).unwrap_or(&placed.id);
            painter.draw_text_regular(
                title,
                RectF::new(row.x + 10.0, row.y, 156.0, row.h),
                11.5,
                -1,
                white,
            );
            let l_btn = RectF::new(row.right() - 78.0, row.y + 4.0, 22.0, 20.0);
            let r_btn = RectF::new(row.right() - 52.0, row.y + 4.0, 22.0, 20.0);
            let x_btn = RectF::new(row.right() - 26.0, row.y + 4.0, 22.0, 20.0);
            painter.fill_rounded_rect(l_btn, 5.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
            painter.fill_rounded_rect(r_btn, 5.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
            painter.fill_rounded_rect(x_btn, 5.0, tokens.accent_red.with_alpha(0.75));
            painter.draw_text("◀", l_btn, 9.5, true, 0, white);
            painter.draw_text("▶", r_btn, 9.5, true, 0, white);
            painter.draw_text("×", x_btn, 11.0, true, 0, white);
            ay += 32.0;
            let _ = i;
        }

        // RIGHT AREA: Widgets Gallery (Toggle ON / OFF)
        painter.draw_text_regular(
            "Widgets Gallery (click to show / hide)",
            RectF::new(290.0, 50.0, 400.0, 18.0),
            11.0,
            -1,
            muted,
        );
        let cols = 3usize;
        let cw = 144.0;
        let ch = 44.0;
        for (idx, meta) in all_widgets().iter().take(18).enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let x = 290.0 + col as f32 * (cw + 10.0);
            let y = 74.0 + row as f32 * (ch + 10.0);
            let r = RectF::new(x, y, cw, ch);
            let enabled = state.config.dock_widgets.iter().any(|w| w.id == meta.id);
            painter.fill_rounded_rect(
                r,
                10.0,
                if enabled {
                    tokens.accent_blue.with_alpha(0.32)
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.07)
                },
            );
            painter.stroke_rounded_rect(
                r,
                10.0,
                if enabled {
                    tokens.accent_blue
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.12)
                },
                1.0,
            );
            painter.draw_text(
                meta.name,
                RectF::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, 18.0),
                11.0,
                true,
                -1,
                white,
            );
            painter.draw_text_regular(
                if enabled { "● Shown in dock" } else { "○ Hidden" },
                RectF::new(r.x + 8.0, r.y + 22.0, r.w - 16.0, 16.0),
                9.5,
                -1,
                muted,
            );
        }

        // BOTTOM SETTINGS BAR: Size, Glass Transparency, Weather City, Taskbar Mode
        let by = 406.0;
        painter.draw_line(
            20.0,
            by - 8.0,
            CUSTOMIZER_W - 20.0,
            by - 8.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.10),
            1.0,
        );

        // Size
        painter.draw_text_regular("Size:", RectF::new(20.0, by, 40.0, 24.0), 11.0, -1, muted);
        for (i, &sz) in DockSize::ALL.iter().enumerate() {
            let r = RectF::new(62.0 + i as f32 * 68.0, by, 62.0, 24.0);
            painter.fill_rounded_rect(
                r,
                6.0,
                if state.config.size == sz {
                    tokens.accent_blue
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.10)
                },
            );
            painter.draw_text(sz.display_name(), r, 10.5, true, 0, white);
        }

        // Glass Transparency
        painter.draw_text_regular("Glass:", RectF::new(280.0, by, 46.0, 24.0), 11.0, -1, muted);
        for (i, (lbl, op)) in [("Light", 0.28f32), ("Medium", 0.38f32), ("Deep", 0.55f32)]
            .iter()
            .enumerate()
        {
            let r = RectF::new(328.0 + i as f32 * 68.0, by, 62.0, 24.0);
            let active = (state.config.glass_opacity - *op).abs() < 0.06;
            painter.fill_rounded_rect(
                r,
                6.0,
                if active {
                    tokens.accent_blue
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.10)
                },
            );
            painter.draw_text(lbl, r, 10.5, true, 0, white);
        }

        // Taskbar + Smart Auto-Hide + Dynamic Island toggles
        let ah_r = RectF::new(540.0, by, 98.0, 24.0);
        let is_r = RectF::new(644.0, by, 96.0, 24.0);
        painter.fill_rounded_rect(
            ah_r,
            6.0,
            if state.config.auto_hide {
                tokens.accent_blue
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.10)
            },
        );
        painter.fill_rounded_rect(
            is_r,
            6.0,
            if state.config.island_enabled {
                tokens.accent_blue
            } else {
                ColorRgba::new(1.0, 1.0, 1.0, 0.10)
            },
        );
        painter.draw_text("Auto-Hide", ah_r, 10.0, true, 0, white);
        painter.draw_text("Dynamic Island", is_r, 10.0, true, 0, white);

        // Weather City Row
        let cy = 444.0;
        painter.draw_text_regular("Weather City:", RectF::new(20.0, cy, 86.0, 24.0), 11.0, -1, muted);
        for (i, (city, _, _)) in CITIES.iter().enumerate() {
            let r = RectF::new(108.0 + i as f32 * 104.0, cy, 98.0, 24.0);
            let active = state.config.weather_city.eq_ignore_ascii_case(city);
            painter.fill_rounded_rect(
                r,
                6.0,
                if active {
                    tokens.accent_blue
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.10)
                },
            );
            painter.draw_text(city, r, 10.5, true, 0, white);
        }

        painter.draw_text_regular(
            "Auto-saved to %APPDATA%\\pane\\config.json",
            RectF::new(20.0, CUSTOMIZER_H - 30.0, CUSTOMIZER_W - 40.0, 20.0),
            10.0,
            0,
            muted,
        );

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

pub fn customizer_hit_test(state: &DockState, active_tab: u8, px: f32, py: f32) -> CustomizerHit {
    if RectF::new(CUSTOMIZER_W - 40.0, 14.0, 26.0, 26.0).contains(px, py) {
        return CustomizerHit::Close;
    }
    if RectF::new(CUSTOMIZER_W - 186.0, 14.0, 134.0, 28.0).contains(px, py) {
        return CustomizerHit::ToggleStartup;
    }
    if RectF::new(200.0, 14.0, 132.0, 28.0).contains(px, py) {
        return CustomizerHit::SelectTab(0);
    }
    if RectF::new(340.0, 14.0, 148.0, 28.0).contains(px, py) {
        return CustomizerHit::SelectTab(1);
    }
    if active_tab == 1 {
        let cols = 2usize;
        let cw = 352.0;
        let ch = 88.0;
        for (i, kind) in DesktopWidgetKind::ALL.iter().enumerate() {
            let x = 20.0 + (i % cols) as f32 * (cw + 16.0);
            let y = 80.0 + (i / cols) as f32 * (ch + 14.0);
            if RectF::new(x, y, cw, ch).contains(px, py) {
                return CustomizerHit::ToggleDesktopWidget(*kind);
            }
        }
        let by = 414.0;
        if RectF::new(20.0, by, 170.0, 32.0).contains(px, py) {
            return CustomizerHit::ToggleDesktopSnap;
        }
        if RectF::new(204.0, by, 170.0, 32.0).contains(px, py) {
            return CustomizerHit::ToggleDesktopZen;
        }
        if RectF::new(CUSTOMIZER_W - 210.0, by, 190.0, 32.0).contains(px, py) {
            return CustomizerHit::ResetDesktopLayout;
        }
        return CustomizerHit::None;
    }

    // Active dock list buttons
    let mut ay = 74.0;
    for i in 0..state.config.dock_widgets.len().min(10) {
        let row = RectF::new(20.0, ay, 250.0, 28.0);
        if RectF::new(row.right() - 78.0, row.y + 4.0, 22.0, 20.0).contains(px, py) {
            return CustomizerHit::MoveLeft(i);
        }
        if RectF::new(row.right() - 52.0, row.y + 4.0, 22.0, 20.0).contains(px, py) {
            return CustomizerHit::MoveRight(i);
        }
        if RectF::new(row.right() - 26.0, row.y + 4.0, 22.0, 20.0).contains(px, py) {
            return CustomizerHit::RemoveActive(i);
        }
        ay += 32.0;
    }

    // Gallery tiles
    let cols = 3usize;
    let cw = 144.0;
    let ch = 44.0;
    for (idx, meta) in all_widgets().iter().take(18).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = 290.0 + col as f32 * (cw + 10.0);
        let y = 74.0 + row as f32 * (ch + 10.0);
        if RectF::new(x, y, cw, ch).contains(px, py) {
            return CustomizerHit::ToggleWidget(meta.id.to_string());
        }
    }

    let by = 406.0;
    for (i, &sz) in DockSize::ALL.iter().enumerate() {
        if RectF::new(62.0 + i as f32 * 68.0, by, 62.0, 24.0).contains(px, py) {
            return CustomizerHit::SetSize(sz);
        }
    }
    for (i, op) in [0.28f32, 0.38f32, 0.55f32].iter().enumerate() {
        if RectF::new(328.0 + i as f32 * 68.0, by, 62.0, 24.0).contains(px, py) {
            return CustomizerHit::SetOpacity(*op);
        }
    }
    if RectF::new(540.0, by, 98.0, 24.0).contains(px, py) {
        return CustomizerHit::ToggleAutoHide;
    }
    if RectF::new(644.0, by, 96.0, 24.0).contains(px, py) {
        return CustomizerHit::ToggleIsland;
    }

    let cy = 444.0;
    for i in 0..CITIES.len() {
        if RectF::new(108.0 + i as f32 * 104.0, cy, 98.0, 24.0).contains(px, py) {
            return CustomizerHit::SetCity(i);
        }
    }

    CustomizerHit::None
}
