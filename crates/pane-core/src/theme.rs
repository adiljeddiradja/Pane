use serde::{Deserialize, Serialize};

use crate::config::DockSize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn hex_rgb(hex: u32, a: f32) -> Self {
        let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
        let b = (hex & 0xFF) as f32 / 255.0;
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockTheme {
    LiquidGlass,
    IosGlass,
    Black,
    White,
    Midnight,
}

impl DockTheme {
    pub const ALL: [DockTheme; 5] = [
        DockTheme::LiquidGlass,
        DockTheme::IosGlass,
        DockTheme::Black,
        DockTheme::White,
        DockTheme::Midnight,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            DockTheme::LiquidGlass => "Liquid Glass",
            DockTheme::IosGlass => "iOS Glass",
            DockTheme::Black => "Black",
            DockTheme::White => "White",
            DockTheme::Midnight => "Midnight",
        }
    }

    pub fn uses_backdrop_shader(self) -> bool {
        matches!(self, DockTheme::LiquidGlass | DockTheme::IosGlass)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub dock_bg: ColorRgba,
    pub dock_rim: ColorRgba,
    pub card_bg: ColorRgba,
    pub card_bg_hover: ColorRgba,
    pub card_border: ColorRgba,
    pub text_primary: ColorRgba,
    pub text_secondary: ColorRgba,
    pub text_muted: ColorRgba,
    pub accent_blue: ColorRgba,
    pub accent_green: ColorRgba,
    pub accent_orange: ColorRgba,
    pub accent_red: ColorRgba,
    pub accent_coral: ColorRgba,
    pub slider_track: ColorRgba,
    pub slider_thumb: ColorRgba,
    pub refraction_strength: f32,
    pub blur_radius: f32,
    pub saturation: f32,
    pub dock_height: f32,
    pub dock_padding_x: f32,
    pub dock_padding_y: f32,
    pub item_gap: f32,
    /// Internal card padding: 12px horizontal, 8px vertical
    pub card_pad_x: f32,
    pub card_pad_y: f32,
    pub corner_radius: f32,
    pub card_radius: f32,
    pub font_title: f32,
    pub font_body: f32,
    pub font_caption: f32,
}

impl ThemeTokens {
    pub fn resolve(theme: DockTheme, size: DockSize) -> Self {
        let (dock_height, pad_x, pad_y, gap, font_title, font_body, font_caption) = match size {
            DockSize::Small => (46.0, 10.0, 6.0, 8.0, 13.0, 10.5, 9.0),
            DockSize::Medium => (54.0, 10.0, 6.0, 8.0, 15.0, 12.0, 10.0),
            DockSize::Large => (62.0, 10.0, 6.0, 8.0, 17.0, 13.5, 11.0),
        };
        // Spec: 22px capsule radius and 14px sub-capsule radius at the 54px default height
        let corner_radius = dock_height * (22.0 / 54.0);
        let card_radius = 14.0 * (dock_height / 54.0);

        let (
            dock_bg,
            dock_rim,
            card_bg,
            card_bg_hover,
            card_border,
            text_primary,
            text_secondary,
            text_muted,
            slider_track,
            refraction_strength,
            blur_radius,
            saturation,
        ) = match theme {
            DockTheme::LiquidGlass => (
                ColorRgba::new(20.0 / 255.0, 22.0 / 255.0, 28.0 / 255.0, 0.38),
                ColorRgba::new(1.0, 1.0, 1.0, 0.22),
                ColorRgba::new(15.0 / 255.0, 17.0 / 255.0, 22.0 / 255.0, 0.42),
                ColorRgba::new(48.0 / 255.0, 54.0 / 255.0, 66.0 / 255.0, 0.58),
                ColorRgba::new(1.0, 1.0, 1.0, 0.12),
                ColorRgba::hex_rgb(0xFFFFFF, 0.98),
                ColorRgba::hex_rgb(0xE2E8F0, 0.86),
                ColorRgba::hex_rgb(0xCBD5E1, 0.72),
                ColorRgba::new(1.0, 1.0, 1.0, 0.18),
                12.0,
                5.5,
                1.28,
            ),
            DockTheme::IosGlass => (
                ColorRgba::new(28.0 / 255.0, 30.0 / 255.0, 36.0 / 255.0, 0.42),
                ColorRgba::new(1.0, 1.0, 1.0, 0.20),
                ColorRgba::new(1.0, 1.0, 1.0, 0.09),
                ColorRgba::new(1.0, 1.0, 1.0, 0.17),
                ColorRgba::new(1.0, 1.0, 1.0, 0.14),
                ColorRgba::hex_rgb(0xFFFFFF, 0.96),
                ColorRgba::hex_rgb(0xDCE4EE, 0.84),
                ColorRgba::hex_rgb(0xB8C4D4, 0.70),
                ColorRgba::new(1.0, 1.0, 1.0, 0.18),
                0.0,
                9.0,
                1.35,
            ),
            DockTheme::Black => (
                ColorRgba::new(18.0 / 255.0, 20.0 / 255.0, 24.0 / 255.0, 0.68),
                ColorRgba::new(1.0, 1.0, 1.0, 0.18),
                ColorRgba::new(1.0, 1.0, 1.0, 0.07),
                ColorRgba::new(1.0, 1.0, 1.0, 0.14),
                ColorRgba::new(1.0, 1.0, 1.0, 0.11),
                ColorRgba::hex_rgb(0xF8FAFC, 0.98),
                ColorRgba::hex_rgb(0xCBD5E1, 0.84),
                ColorRgba::hex_rgb(0x94A3B8, 0.68),
                ColorRgba::new(1.0, 1.0, 1.0, 0.16),
                0.0,
                0.0,
                1.0,
            ),
            DockTheme::White => (
                ColorRgba::new(244.0 / 255.0, 246.0 / 255.0, 250.0 / 255.0, 0.62),
                ColorRgba::new(1.0, 1.0, 1.0, 0.55),
                ColorRgba::new(0.0, 0.0, 0.0, 0.06),
                ColorRgba::new(0.0, 0.0, 0.0, 0.12),
                ColorRgba::new(0.0, 0.0, 0.0, 0.10),
                ColorRgba::hex_rgb(0x0F172A, 0.96),
                ColorRgba::hex_rgb(0x334155, 0.84),
                ColorRgba::hex_rgb(0x475569, 0.74),
                ColorRgba::new(0.0, 0.0, 0.0, 0.14),
                0.0,
                0.0,
                1.0,
            ),
            DockTheme::Midnight => (
                ColorRgba::new(12.0 / 255.0, 14.0 / 255.0, 18.0 / 255.0, 0.64),
                ColorRgba::new(0.88, 0.93, 1.0, 0.22),
                ColorRgba::new(1.0, 1.0, 1.0, 0.07),
                ColorRgba::new(1.0, 1.0, 1.0, 0.15),
                ColorRgba::new(1.0, 1.0, 1.0, 0.12),
                ColorRgba::hex_rgb(0xFFFFFF, 0.98),
                ColorRgba::hex_rgb(0xD1D5DB, 0.82),
                ColorRgba::hex_rgb(0x9CA3AF, 0.66),
                ColorRgba::new(1.0, 1.0, 1.0, 0.16),
                0.0,
                0.0,
                1.0,
            ),
        };

        Self {
            dock_bg,
            dock_rim,
            card_bg,
            card_bg_hover,
            card_border,
            text_primary,
            text_secondary,
            text_muted,
            accent_blue: ColorRgba::hex_rgb(0x2589FF, 1.0),
            accent_green: ColorRgba::hex_rgb(0x22C55E, 1.0),
            accent_orange: ColorRgba::hex_rgb(0xF59E0B, 1.0),
            accent_red: ColorRgba::hex_rgb(0xEF4444, 1.0),
            accent_coral: ColorRgba::hex_rgb(0xD97757, 1.0),
            slider_track,
            slider_thumb: ColorRgba::hex_rgb(0xFFFFFF, 1.0),
            refraction_strength,
            blur_radius,
            saturation,
            dock_height,
            dock_padding_x: pad_x,
            dock_padding_y: pad_y,
            item_gap: gap,
            card_pad_x: 12.0,
            card_pad_y: 8.0,
            corner_radius,
            card_radius,
            font_title,
            font_body,
            font_caption,
        }
    }
}
