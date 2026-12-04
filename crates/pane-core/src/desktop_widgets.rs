use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::AppConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DesktopWidgetKind {
    GiantClock,
    MonthlyCalendar,
    WeatherCard,
    SystemTelemetry,
    NowPlayingVinyl,
    StickyNotes,
}

impl DesktopWidgetKind {
    pub const ALL: [DesktopWidgetKind; 6] = [
        DesktopWidgetKind::GiantClock,
        DesktopWidgetKind::MonthlyCalendar,
        DesktopWidgetKind::WeatherCard,
        DesktopWidgetKind::SystemTelemetry,
        DesktopWidgetKind::NowPlayingVinyl,
        DesktopWidgetKind::StickyNotes,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            DesktopWidgetKind::GiantClock => "Giant Clock & Date",
            DesktopWidgetKind::MonthlyCalendar => "Monthly Glass Calendar",
            DesktopWidgetKind::WeatherCard => "Live Weather & 3-Day",
            DesktopWidgetKind::SystemTelemetry => "System Telemetry",
            DesktopWidgetKind::NowPlayingVinyl => "Now Playing Vinyl",
            DesktopWidgetKind::StickyNotes => "Sticky Notes & To-Do",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            DesktopWidgetKind::GiantClock => "Mond-style giant typography clock & greeting",
            DesktopWidgetKind::MonthlyCalendar => "Permanent calendar with < > month navigation",
            DesktopWidgetKind::WeatherCard => "Live temp, humidity & 3-day Open-Meteo forecast",
            DesktopWidgetKind::SystemTelemetry => "CPU, RAM, Disk C: & Network sparklines",
            DesktopWidgetKind::NowPlayingVinyl => "SMTC cover art, visualizer & playback controls",
            DesktopWidgetKind::StickyNotes => "Type notes & check off tasks directly on desktop",
        }
    }

    pub fn base_size(self) -> (f32, f32) {
        match self {
            DesktopWidgetKind::GiantClock => (320.0, 150.0),
            DesktopWidgetKind::MonthlyCalendar => (264.0, 248.0),
            DesktopWidgetKind::WeatherCard => (264.0, 168.0),
            DesktopWidgetKind::SystemTelemetry => (264.0, 184.0),
            DesktopWidgetKind::NowPlayingVinyl => (290.0, 114.0),
            DesktopWidgetKind::StickyNotes => (264.0, 210.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetScale {
    Small,
    Medium,
    Large,
}

impl WidgetScale {
    pub fn factor(self) -> f32 {
        match self {
            WidgetScale::Small => 0.85,
            WidgetScale::Medium => 1.0,
            WidgetScale::Large => 1.18,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DesktopWidgetStyle {
    FrostedDark,
    FrostedLight,
    MinimalistTypographic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockStyle {
    StackedBold,
    SplitModern,
    AnalogGlass,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopWidgetItem {
    pub kind: DesktopWidgetKind,
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub scale: WidgetScale,
    pub style: DesktopWidgetStyle,
    pub opacity: f32,
    pub locked: bool,
    #[serde(default = "default_clock_style")]
    pub clock_style: ClockStyle,
}

fn default_clock_style() -> ClockStyle {
    ClockStyle::StackedBold
}

impl DesktopWidgetItem {
    pub fn scaled_size(&self) -> (f32, f32) {
        let (bw, bh) = self.kind.base_size();
        let f = self.scale.factor();
        (bw * f, bh * f)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopWidgetsConfig {
    pub snap_to_grid: bool,
    pub zen_mode: bool,
    pub sticky_text: String,
    pub widgets: Vec<DesktopWidgetItem>,
}

impl Default for DesktopWidgetsConfig {
    fn default() -> Self {
        Self::default_for_screen(1920.0, 1080.0)
    }
}

impl DesktopWidgetsConfig {
    pub fn default_for_screen(screen_w: f32, _screen_h: f32) -> Self {
        let right_x = (screen_w - 304.0).max(32.0);
        Self {
            snap_to_grid: true,
            zen_mode: false,
            sticky_text: "Click here to type a quick desktop note...".to_string(),
            widgets: vec![
                DesktopWidgetItem {
                    kind: DesktopWidgetKind::GiantClock,
                    enabled: true,
                    x: 48.0,
                    y: 48.0,
                    scale: WidgetScale::Medium,
                    style: DesktopWidgetStyle::MinimalistTypographic,
                    opacity: 0.45,
                    locked: false,
                    clock_style: ClockStyle::StackedBold,
                },
                DesktopWidgetItem {
                    kind: DesktopWidgetKind::WeatherCard,
                    enabled: true,
                    x: 48.0,
                    y: 224.0,
                    scale: WidgetScale::Medium,
                    style: DesktopWidgetStyle::FrostedDark,
                    opacity: 0.48,
                    locked: false,
                    clock_style: ClockStyle::StackedBold,
                },
                DesktopWidgetItem {
                    kind: DesktopWidgetKind::NowPlayingVinyl,
                    enabled: true,
                    x: 48.0,
                    y: 416.0,
                    scale: WidgetScale::Medium,
                    style: DesktopWidgetStyle::FrostedDark,
                    opacity: 0.48,
                    locked: false,
                    clock_style: ClockStyle::StackedBold,
                },
                DesktopWidgetItem {
                    kind: DesktopWidgetKind::MonthlyCalendar,
                    enabled: true,
                    x: right_x,
                    y: 48.0,
                    scale: WidgetScale::Medium,
                    style: DesktopWidgetStyle::FrostedDark,
                    opacity: 0.48,
                    locked: false,
                    clock_style: ClockStyle::StackedBold,
                },
                DesktopWidgetItem {
                    kind: DesktopWidgetKind::SystemTelemetry,
                    enabled: true,
                    x: right_x,
                    y: 320.0,
                    scale: WidgetScale::Medium,
                    style: DesktopWidgetStyle::FrostedDark,
                    opacity: 0.48,
                    locked: false,
                    clock_style: ClockStyle::StackedBold,
                },
                DesktopWidgetItem {
                    kind: DesktopWidgetKind::StickyNotes,
                    enabled: false,
                    x: right_x,
                    y: 528.0,
                    scale: WidgetScale::Medium,
                    style: DesktopWidgetStyle::FrostedDark,
                    opacity: 0.50,
                    locked: false,
                    clock_style: ClockStyle::StackedBold,
                },
            ],
        }
    }

    pub fn path() -> PathBuf {
        AppConfig::data_dir().join("desktop_widgets.json")
    }

    pub fn load_or_default(screen_w: f32, screen_h: f32) -> Self {
        let p = Self::path();
        if let Ok(bytes) = fs::read(&p) {
            if let Ok(cfg) = serde_json::from_slice::<Self>(&bytes) {
                if !cfg.widgets.is_empty() {
                    return cfg;
                }
            }
        }
        let def = Self::default_for_screen(screen_w, screen_h);
        let _ = def.save_atomic();
        def
    }

    pub fn save_atomic(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(&tmp, data)?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(tmp, path)
    }

    pub fn any_visible(&self) -> bool {
        !self.zen_mode && self.widgets.iter().any(|w| w.enabled)
    }
}
