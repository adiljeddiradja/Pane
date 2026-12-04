use pane_core::{
    AppConfig, ColorRgba, DockEdge, DockSize, DockTheme, FullscreenBehavior, RectF, TaskbarMode,
    ThemeTokens,
};
use pane_render::{DCompSurface, GpuDevice, WidgetPainter};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const SETTINGS_W: f32 = 520.0;
pub const SETTINGS_H: f32 = 460.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsHit {
    None,
    Close,
    SetTheme(DockTheme),
    SetSize(DockSize),
    SetEdge(DockEdge),
    SetTaskbar(TaskbarMode),
    ToggleReserveWorkArea,
    ToggleFullscreenRetreat,
    ToggleStartup,
}

pub fn render_settings(gpu: &GpuDevice, surface: &DCompSurface, cfg: &AppConfig) {
    let tokens = ThemeTokens::resolve(cfg.theme, cfg.size);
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
            RectF::new(0.0, 0.0, SETTINGS_W, SETTINGS_H),
            12.0,
            ColorRgba::hex_rgb(0x141820, 0.60),
        );
        painter.stroke_rounded_rect(
            RectF::new(0.5, 0.5, SETTINGS_W - 1.0, SETTINGS_H - 1.0),
            16.0,
            ColorRgba::new(1.0, 1.0, 1.0, 0.14),
            1.0,
        );

        painter.draw_text(
            "LumaBar Settings",
            RectF::new(22.0, 16.0, 260.0, 28.0),
            17.0,
            true,
            -1,
            ColorRgba::hex_rgb(0xFFFFFF, 0.98),
        );
        painter.draw_text(
            "×",
            RectF::new(SETTINGS_W - 42.0, 16.0, 26.0, 26.0),
            16.0,
            true,
            0,
            ColorRgba::hex_rgb(0xCBD5E1, 0.95),
        );

        // 1. Themes (5 pills)
        painter.draw_text_regular("Appearance — 5 Styles", RectF::new(22.0, 56.0, 300.0, 18.0), 11.5, -1, ColorRgba::hex_rgb(0x94A3B8, 0.9));
        for (i, &th) in DockTheme::ALL.iter().enumerate() {
            let r = RectF::new(22.0 + (i as f32) * 96.0, 78.0, 90.0, 30.0);
            let col = if cfg.theme == th {
                tokens.accent_blue
            } else {
                ColorRgba::hex_rgb(0x1E2430, 0.95)
            };
            painter.fill_rounded_rect(r, 8.0, col);
            painter.draw_text(th.display_name(), r, 10.5, true, 0, ColorRgba::hex_rgb(0xFFFFFF, 0.96));
        }

        // 2. Sizes (3 pills)
        painter.draw_text_regular("Dock Size", RectF::new(22.0, 122.0, 200.0, 18.0), 11.5, -1, ColorRgba::hex_rgb(0x94A3B8, 0.9));
        for (i, &sz) in DockSize::ALL.iter().enumerate() {
            let r = RectF::new(22.0 + (i as f32) * 106.0, 144.0, 98.0, 30.0);
            let col = if cfg.size == sz {
                tokens.accent_blue
            } else {
                ColorRgba::hex_rgb(0x1E2430, 0.95)
            };
            painter.fill_rounded_rect(r, 8.0, col);
            painter.draw_text(sz.display_name(), r, 11.5, true, 0, ColorRgba::hex_rgb(0xFFFFFF, 0.96));
        }

        // 3. Dock Edge
        painter.draw_text_regular("Screen Edge", RectF::new(22.0, 188.0, 200.0, 18.0), 11.5, -1, ColorRgba::hex_rgb(0x94A3B8, 0.9));
        for (i, (edge, lbl)) in [(DockEdge::Bottom, "Bottom Edge"), (DockEdge::Top, "Top Edge")].iter().enumerate() {
            let r = RectF::new(22.0 + (i as f32) * 150.0, 210.0, 140.0, 30.0);
            let col = if cfg.edge == *edge {
                tokens.accent_blue
            } else {
                ColorRgba::hex_rgb(0x1E2430, 0.95)
            };
            painter.fill_rounded_rect(r, 8.0, col);
            painter.draw_text(lbl, r, 11.5, true, 0, ColorRgba::hex_rgb(0xFFFFFF, 0.96));
        }

        // 4. Windows Taskbar Mode
        painter.draw_text_regular("Windows Taskbar Integration (Non-Destructive)", RectF::new(22.0, 254.0, 380.0, 18.0), 11.5, -1, ColorRgba::hex_rgb(0x94A3B8, 0.9));
        for (i, &mode) in [TaskbarMode::AutoHide, TaskbarMode::HideCompletely, TaskbarMode::KeepNative].iter().enumerate() {
            let r = RectF::new(22.0 + (i as f32) * 160.0, 276.0, 152.0, 30.0);
            let col = if cfg.taskbar_mode == mode {
                tokens.accent_blue
            } else {
                ColorRgba::hex_rgb(0x1E2430, 0.95)
            };
            painter.fill_rounded_rect(r, 8.0, col);
            let short = match mode {
                TaskbarMode::AutoHide => "Auto-Hide",
                TaskbarMode::HideCompletely => "Hide Completely",
                TaskbarMode::KeepNative => "Keep Native",
            };
            painter.draw_text(short, r, 11.0, true, 0, ColorRgba::hex_rgb(0xFFFFFF, 0.96));
        }

        // 5. Toggles
        let toggles = [
            ("Reserve AppBar Work Area", cfg.reserve_work_area, 322.0),
            (
                "Auto-Retreat on Fullscreen Games / Video",
                cfg.fullscreen_behavior == FullscreenBehavior::AutoRetreat,
                358.0,
            ),
            ("Launch at Windows Startup", cfg.launch_at_startup, 394.0),
        ];
        for (label, on, y) in toggles {
            let row = RectF::new(22.0, y, SETTINGS_W - 44.0, 30.0);
            painter.fill_rounded_rect(row, 8.0, ColorRgba::hex_rgb(0x181D27, 0.95));
            painter.draw_text_regular(
                label,
                RectF::new(row.x + 12.0, row.y, row.w - 70.0, row.h),
                12.0,
                -1,
                ColorRgba::hex_rgb(0xE2E8F0, 0.95),
            );
            let pill = RectF::new(row.right() - 52.0, row.y + 5.0, 42.0, 20.0);
            painter.fill_rounded_rect(
                pill,
                10.0,
                if on {
                    tokens.accent_green
                } else {
                    ColorRgba::hex_rgb(0x334155, 0.9)
                },
            );
            painter.draw_text(
                if on { "ON" } else { "OFF" },
                pill,
                9.5,
                true,
                0,
                ColorRgba::hex_rgb(0xFFFFFF, 0.98),
            );
        }

        // About footer
        painter.draw_text_regular(
            "LumaBar Rust v1.0.0 · Pure Win32/D2D1/DirectComposition · Zero Telemetry · Hotkeys: Alt+Space, Ctrl+Alt+W",
            RectF::new(22.0, SETTINGS_H - 28.0, SETTINGS_W - 44.0, 20.0),
            9.5,
            0,
            ColorRgba::hex_rgb(0x64748B, 0.95),
        );

        let _ = surface.d2d_ctx.EndDraw(None, None);
    }
    surface.present(gpu);
}

pub fn settings_hit_test(px: f32, py: f32) -> SettingsHit {
    if RectF::new(SETTINGS_W - 42.0, 16.0, 26.0, 26.0).contains(px, py) {
        return SettingsHit::Close;
    }
    for (i, &th) in DockTheme::ALL.iter().enumerate() {
        if RectF::new(22.0 + (i as f32) * 96.0, 78.0, 90.0, 30.0).contains(px, py) {
            return SettingsHit::SetTheme(th);
        }
    }
    for (i, &sz) in DockSize::ALL.iter().enumerate() {
        if RectF::new(22.0 + (i as f32) * 106.0, 144.0, 98.0, 30.0).contains(px, py) {
            return SettingsHit::SetSize(sz);
        }
    }
    for (i, edge) in [DockEdge::Bottom, DockEdge::Top].iter().enumerate() {
        if RectF::new(22.0 + (i as f32) * 150.0, 210.0, 140.0, 30.0).contains(px, py) {
            return SettingsHit::SetEdge(*edge);
        }
    }
    for (i, mode) in [TaskbarMode::AutoHide, TaskbarMode::HideCompletely, TaskbarMode::KeepNative].iter().enumerate() {
        if RectF::new(22.0 + (i as f32) * 160.0, 276.0, 152.0, 30.0).contains(px, py) {
            return SettingsHit::SetTaskbar(*mode);
        }
    }
    if RectF::new(22.0, 322.0, SETTINGS_W - 44.0, 30.0).contains(px, py) {
        return SettingsHit::ToggleReserveWorkArea;
    }
    if RectF::new(22.0, 358.0, SETTINGS_W - 44.0, 30.0).contains(px, py) {
        return SettingsHit::ToggleFullscreenRetreat;
    }
    if RectF::new(22.0, 394.0, SETTINGS_W - 44.0, 30.0).contains(px, py) {
        return SettingsHit::ToggleStartup;
    }
    SettingsHit::None
}
