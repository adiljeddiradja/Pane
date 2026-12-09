use pane_core::{
    ColorRgba, DesktopWidgetKind, DesktopWidgetsConfig, DockSize, DockState, LayoutPreset, RectF,
    TaskbarMode, ThemeTokens,
};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use pane_widgets::{all_widgets, find_widget_meta};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const CUSTOMIZER_W: f32 = 760.0;
pub const CUSTOMIZER_H: f32 = 520.0;

pub const CITIES_PER_PAGE: usize = 5;

/// Complete Indonesian weather locations (all 38 provinces + major hubs) & international cities.
pub const CITIES: &[(&str, f64, f64)] = &[
    // Jawa & Ibu Kota
    ("Jakarta", -6.2088, 106.8456),
    ("Bandung", -6.9175, 107.6191),
    ("Surabaya", -7.2575, 112.7521),
    ("Semarang", -6.9667, 110.4167),
    ("Yogyakarta", -7.7956, 110.3695),
    ("Malang", -7.9666, 112.6326),
    ("Serang", -6.1200, 106.1503),
    ("Bogor", -6.5971, 106.8060),
    ("Bekasi", -6.2383, 106.9756),
    ("Tangerang", -6.1783, 106.6319),
    // Sumatra (10 provinsi + Batam)
    ("Jambi", -1.6101, 103.6131),
    ("Medan", 3.5952, 98.6722),
    ("Palembang", -2.9761, 104.7754),
    ("Padang", -0.9471, 100.4172),
    ("Pekanbaru", 0.5071, 101.4478),
    ("Banda Aceh", 5.5483, 95.3238),
    ("Batam", 1.0456, 104.0305),
    ("Tanjungpinang", 0.9168, 104.4433),
    ("Bengkulu", -3.7928, 102.2608),
    ("Bandar Lampung", -5.4292, 105.2610),
    ("Pangkalpinang", -2.1316, 106.1169),
    // Bali & Nusa Tenggara (3 provinsi)
    ("Denpasar", -8.6705, 115.2126),
    ("Mataram", -8.5833, 116.1167),
    ("Kupang", -10.1772, 123.6070),
    // Kalimantan (5 provinsi + Balikpapan)
    ("Pontianak", -0.0263, 109.3425),
    ("Palangka Raya", -2.2136, 113.9108),
    ("Banjarmasin", -3.3194, 114.5908),
    ("Samarinda", -0.5022, 117.1536),
    ("Balikpapan", -1.2379, 116.8529),
    ("Tanjung Selor", 2.8375, 117.3653),
    // Sulawesi (6 provinsi)
    ("Makassar", -5.1477, 119.4327),
    ("Manado", 1.4748, 124.8421),
    ("Palu", -0.8917, 119.8707),
    ("Kendari", -3.9985, 122.5129),
    ("Gorontalo", 0.5435, 123.0568),
    ("Mamuju", -2.6748, 118.8885),
    // Maluku (2 provinsi)
    ("Ambon", -3.6954, 128.1814),
    ("Sofifi", 0.7372, 127.5588),
    ("Ternate", 0.7893, 127.3870),
    // Papua (6 provinsi)
    ("Jayapura", -2.5916, 140.6690),
    ("Manokwari", -0.8615, 134.0620),
    ("Sorong", -0.8762, 131.2558),
    ("Nabire", -3.3667, 135.4833),
    ("Wamena", -4.0958, 138.9442),
    ("Merauke", -8.4932, 140.4018),
    // International
    ("Singapore", 1.3521, 103.8198),
    ("Kuala Lumpur", 3.1390, 101.6869),
    ("Tokyo", 35.6762, 139.6503),
    ("Seoul", 37.5665, 126.9780),
    ("London", 51.5074, -0.1278),
];

pub fn city_page_count() -> usize {
    (CITIES.len() + CITIES_PER_PAGE - 1) / CITIES_PER_PAGE
}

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
    CityPrevPage,
    CityNextPage,
    SetTaskbarMode(TaskbarMode),
    ToggleAutoHide,
    ToggleIsland,
    ToggleStartup,
    SelectTab(u8), // 0 = Dock & Island, 1 = Desktop Widgets
    ToggleDesktopWidget(DesktopWidgetKind),
    ToggleDesktopSnap,
    ToggleDesktopZen,
    ResetDesktopLayout,
    TogglePet,
    CyclePetHabitat,
    CyclePetSize,
    TogglePetSleep,
    ApplyPreset(LayoutPreset),
    ToggleAdaptiveTint,
    CycleHydrationInterval,
}

pub fn render_customizer(
    gpu: &GpuDevice,
    surface: &DCompSurface,
    state: &DockState,
    desktop_cfg: &DesktopWidgetsConfig,
    active_tab: u8,
    city_page: usize,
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

        // 3-tab switcher: Dock & Island | Desktop Widgets | Presets
        let tab0 = RectF::new(186.0, 14.0, 118.0, 28.0);
        let tab1 = RectF::new(310.0, 14.0, 132.0, 28.0);
        let tab2 = RectF::new(448.0, 14.0, 92.0, 28.0);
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
        painter.fill_rounded_rect(
            tab2,
            8.0,
            if active_tab == 2 { tokens.accent_blue } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
        );
        painter.draw_text("Dock & Island", tab0, 11.0, true, 0, white);
        painter.draw_text("Desktop Widgets", tab1, 11.0, true, 0, white);
        painter.draw_text("Presets", tab2, 11.0, true, 0, white);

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
        painter.draw_ios_close(close_r.x + 13.0, close_r.y + 13.0, 4.4, white);

        if active_tab == 2 {
            // --- ONE-CLICK PRESETS & CHAMELEON GLASS TAB ---
            painter.draw_text_regular(
                "One-Click Layout Presets — instantly configure Dock, Dynamic Island, Desktop Widgets & Pani",
                RectF::new(20.0, 52.0, CUSTOMIZER_W - 40.0, 18.0),
                11.0,
                -1,
                muted,
            );
            let cols = 2usize;
            let cw = 352.0;
            let ch = 104.0;
            for (i, preset) in LayoutPreset::ALL.iter().enumerate() {
                let x = 20.0 + (i % cols) as f32 * (cw + 16.0);
                let y = 82.0 + (i / cols) as f32 * (ch + 16.0);
                let r = RectF::new(x, y, cw, ch);
                let is_active = state.config.active_preset.as_deref() == Some(preset.id());
                painter.fill_rounded_rect(
                    r,
                    14.0,
                    if is_active {
                        tokens.accent_blue.with_alpha(0.28)
                    } else {
                        ColorRgba::new(1.0, 1.0, 1.0, 0.07)
                    },
                );
                painter.stroke_rounded_rect(
                    r,
                    14.0,
                    if is_active {
                        tokens.accent_blue
                    } else {
                        ColorRgba::new(1.0, 1.0, 1.0, 0.14)
                    },
                    1.2,
                );
                painter.draw_text(
                    preset.title(),
                    RectF::new(r.x + 16.0, r.y + 14.0, r.w - 108.0, 22.0),
                    14.5,
                    true,
                    -1,
                    white,
                );
                painter.draw_text_regular(
                    preset.subtitle(),
                    RectF::new(r.x + 16.0, r.y + 42.0, r.w - 32.0, 44.0),
                    10.8,
                    -1,
                    muted,
                );
                let badge = RectF::new(r.right() - 82.0, r.y + 14.0, 68.0, 24.0);
                painter.fill_rounded_rect(
                    badge,
                    12.0,
                    if is_active {
                        ColorRgba::hex_rgb(0x30D158, 0.90)
                    } else {
                        ColorRgba::new(1.0, 1.0, 1.0, 0.14)
                    },
                );
                painter.draw_text(
                    if is_active { "Active" } else { "Apply" },
                    badge,
                    10.2,
                    true,
                    0,
                    white,
                );
            }

            let sy = 340.0;
            let tint_r = RectF::new(20.0, sy, 352.0, 56.0);
            let tint_on = state.config.adaptive_wallpaper_tint;
            let accent_preview = state
                .wallpaper_accent
                .unwrap_or(ColorRgba::hex_rgb(0x38D6FF, 1.0));
            painter.fill_rounded_rect(
                tint_r,
                12.0,
                if tint_on {
                    accent_preview.with_alpha(0.22)
                } else {
                    ColorRgba::new(1.0, 1.0, 1.0, 0.06)
                },
            );
            painter.stroke_rounded_rect(
                tint_r,
                12.0,
                if tint_on { accent_preview.with_alpha(0.85) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.12) },
                1.0,
            );
            painter.fill_circle(tint_r.x + 24.0, tint_r.y + 28.0, 10.0, accent_preview);
            painter.draw_text(
                "Adaptive Wallpaper Tint",
                RectF::new(tint_r.x + 44.0, tint_r.y + 10.0, 220.0, 18.0),
                12.5,
                true,
                -1,
                white,
            );
            painter.draw_text_regular(
                "Chameleon Glass border & Pani aura from wallpaper",
                RectF::new(tint_r.x + 44.0, tint_r.y + 30.0, 232.0, 16.0),
                9.8,
                -1,
                muted,
            );
            let tint_sw = RectF::new(tint_r.right() - 62.0, tint_r.y + 15.0, 48.0, 26.0);
            painter.fill_rounded_rect(
                tint_sw,
                13.0,
                if tint_on { ColorRgba::hex_rgb(0x30D158, 0.92) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.14) },
            );
            painter.draw_text(if tint_on { "ON" } else { "OFF" }, tint_sw, 10.0, true, 0, white);

            let hyd_r = RectF::new(388.0, sy, 352.0, 56.0);
            let mins = state.config.pet.hydration_interval_mins;
            painter.fill_rounded_rect(hyd_r, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.06));
            painter.stroke_rounded_rect(hyd_r, 12.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12), 1.0);
            painter.draw_text(
                "Pani Hydration Reminder",
                RectF::new(hyd_r.x + 16.0, hyd_r.y + 10.0, 220.0, 18.0),
                12.5,
                true,
                -1,
                white,
            );
            painter.draw_text_regular(
                "Click to cycle interval (Off / 45m / 90m / 120m)",
                RectF::new(hyd_r.x + 16.0, hyd_r.y + 30.0, 236.0, 16.0),
                9.8,
                -1,
                muted,
            );
            let hyd_pill = RectF::new(hyd_r.right() - 78.0, hyd_r.y + 15.0, 64.0, 26.0);
            painter.fill_rounded_rect(
                hyd_pill,
                13.0,
                if mins > 0 { ColorRgba::hex_rgb(0x06B6D4, 0.85) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.14) },
            );
            painter.draw_text(
                &if mins == 0 { "OFF".to_string() } else { format!("{mins} min") },
                hyd_pill,
                10.0,
                true,
                0,
                white,
            );

            painter.draw_text_regular(
                "Shortcuts: Win+Shift+V (Clipboard History)  ·  Alt+Space (Toggle Dock)  ·  Double-click Pani (Quick Note)",
                RectF::new(20.0, CUSTOMIZER_H - 32.0, CUSTOMIZER_W - 40.0, 20.0),
                10.0,
                0,
                muted,
            );
            let _ = surface.d2d_ctx.EndDraw(None, None);
            surface.present(gpu);
            return;
        }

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
            let by = 406.0;
            let snap_r = RectF::new(20.0, by, 170.0, 30.0);
            let zen_r = RectF::new(204.0, by, 170.0, 30.0);
            let rst_r = RectF::new(CUSTOMIZER_W - 210.0, by, 190.0, 30.0);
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

            // Pani Companion row
            let py_row = 446.0;
            let pet_cfg = &state.config.pet;
            let pet_on_r = RectF::new(20.0, py_row, 162.0, 30.0);
            let pet_hab_r = RectF::new(194.0, py_row, 214.0, 30.0);
            let pet_sz_r = RectF::new(420.0, py_row, 158.0, 30.0);
            let pet_sl_r = RectF::new(590.0, py_row, 150.0, 30.0);
            painter.fill_rounded_rect(
                pet_on_r,
                8.0,
                if pet_cfg.enabled { ColorRgba::hex_rgb(0x06B6D4, 0.88) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
            );
            painter.fill_rounded_rect(pet_hab_r, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
            painter.fill_rounded_rect(pet_sz_r, 8.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
            painter.fill_rounded_rect(
                pet_sl_r,
                8.0,
                if pet_cfg.sleep { ColorRgba::hex_rgb(0x6366F1, 0.85) } else { ColorRgba::new(1.0, 1.0, 1.0, 0.10) },
            );
            painter.draw_text(
                if pet_cfg.enabled { "Pani Pet: ON" } else { "Pani Pet: OFF" },
                pet_on_r,
                11.0,
                true,
                0,
                white,
            );
            painter.draw_text(
                &format!("Habitat: {}", pet_cfg.habitat.display_name()),
                pet_hab_r,
                10.8,
                true,
                0,
                white,
            );
            painter.draw_text(
                &format!("Size: {}", pet_cfg.size.display_name()),
                pet_sz_r,
                10.8,
                true,
                0,
                white,
            );
            painter.draw_text(
                if pet_cfg.sleep { "Sleep: ON" } else { "Sleep: OFF" },
                pet_sl_r,
                10.8,
                true,
                0,
                white,
            );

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

        // Weather City Row (Paged — all 38 Indonesian provinces + international cities)
        let cy = 444.0;
        let total_pages = city_page_count();
        let page = city_page.min(total_pages.saturating_sub(1));
        let start = page * CITIES_PER_PAGE;
        let end = (start + CITIES_PER_PAGE).min(CITIES.len());

        painter.draw_text_regular("Weather City:", RectF::new(20.0, cy, 84.0, 24.0), 11.0, -1, muted);
        for (slot, idx) in (start..end).enumerate() {
            let (city, _, _) = CITIES[idx];
            let r = RectF::new(106.0 + slot as f32 * 106.0, cy, 100.0, 24.0);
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
            painter.draw_text(city, r, 10.0, true, 0, white);
        }

        // Pagination controls: ◀  1/10  ▶
        let prev_r = RectF::new(CUSTOMIZER_W - 118.0, cy, 24.0, 24.0);
        let lbl_r = RectF::new(CUSTOMIZER_W - 92.0, cy, 44.0, 24.0);
        let next_r = RectF::new(CUSTOMIZER_W - 46.0, cy, 24.0, 24.0);
        painter.fill_rounded_rect(prev_r, 6.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
        painter.fill_rounded_rect(next_r, 6.0, ColorRgba::new(1.0, 1.0, 1.0, 0.12));
        painter.draw_text("\u{25C0}", prev_r, 9.5, true, 0, white);
        painter.draw_text_regular(&format!("{}/{}", page + 1, total_pages), lbl_r, 10.0, 0, muted);
        painter.draw_text("\u{25B6}", next_r, 9.5, true, 0, white);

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

pub fn customizer_hit_test(
    state: &DockState,
    active_tab: u8,
    city_page: usize,
    px: f32,
    py: f32,
) -> CustomizerHit {
    if RectF::new(CUSTOMIZER_W - 40.0, 14.0, 26.0, 26.0).contains(px, py) {
        return CustomizerHit::Close;
    }
    if RectF::new(CUSTOMIZER_W - 186.0, 14.0, 134.0, 28.0).contains(px, py) {
        return CustomizerHit::ToggleStartup;
    }
    if RectF::new(186.0, 14.0, 118.0, 28.0).contains(px, py) {
        return CustomizerHit::SelectTab(0);
    }
    if RectF::new(310.0, 14.0, 132.0, 28.0).contains(px, py) {
        return CustomizerHit::SelectTab(1);
    }
    if RectF::new(448.0, 14.0, 92.0, 28.0).contains(px, py) {
        return CustomizerHit::SelectTab(2);
    }
    if active_tab == 2 {
        let cols = 2usize;
        let cw = 352.0;
        let ch = 104.0;
        for (i, preset) in LayoutPreset::ALL.iter().enumerate() {
            let x = 20.0 + (i % cols) as f32 * (cw + 16.0);
            let y = 82.0 + (i / cols) as f32 * (ch + 16.0);
            if RectF::new(x, y, cw, ch).contains(px, py) {
                return CustomizerHit::ApplyPreset(*preset);
            }
        }
        if RectF::new(20.0, 340.0, 352.0, 56.0).contains(px, py) {
            return CustomizerHit::ToggleAdaptiveTint;
        }
        if RectF::new(388.0, 340.0, 352.0, 56.0).contains(px, py) {
            return CustomizerHit::CycleHydrationInterval;
        }
        return CustomizerHit::None;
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
        let by = 406.0;
        if RectF::new(20.0, by, 170.0, 30.0).contains(px, py) {
            return CustomizerHit::ToggleDesktopSnap;
        }
        if RectF::new(204.0, by, 170.0, 30.0).contains(px, py) {
            return CustomizerHit::ToggleDesktopZen;
        }
        if RectF::new(CUSTOMIZER_W - 210.0, by, 190.0, 30.0).contains(px, py) {
            return CustomizerHit::ResetDesktopLayout;
        }
        let py_row = 446.0;
        if RectF::new(20.0, py_row, 162.0, 30.0).contains(px, py) {
            return CustomizerHit::TogglePet;
        }
        if RectF::new(194.0, py_row, 214.0, 30.0).contains(px, py) {
            return CustomizerHit::CyclePetHabitat;
        }
        if RectF::new(420.0, py_row, 158.0, 30.0).contains(px, py) {
            return CustomizerHit::CyclePetSize;
        }
        if RectF::new(590.0, py_row, 150.0, 30.0).contains(px, py) {
            return CustomizerHit::TogglePetSleep;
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
    if RectF::new(CUSTOMIZER_W - 118.0, cy, 24.0, 24.0).contains(px, py) {
        return CustomizerHit::CityPrevPage;
    }
    if RectF::new(CUSTOMIZER_W - 46.0, cy, 24.0, 24.0).contains(px, py) {
        return CustomizerHit::CityNextPage;
    }
    let total_pages = city_page_count();
    let page = city_page.min(total_pages.saturating_sub(1));
    let start = page * CITIES_PER_PAGE;
    let end = (start + CITIES_PER_PAGE).min(CITIES.len());
    for (slot, idx) in (start..end).enumerate() {
        if RectF::new(106.0 + slot as f32 * 106.0, cy, 100.0, 24.0).contains(px, py) {
            return CustomizerHit::SetCity(idx);
        }
    }

    CustomizerHit::None
}
