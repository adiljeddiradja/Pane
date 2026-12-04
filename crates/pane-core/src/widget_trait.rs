use serde::{Deserialize, Serialize};

use crate::theme::ColorRgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetCategory {
    Clocks,
    Productivity,
    System,
    AppsAndFiles,
    MediaAndAudio,
    Ai,
    Analytics,
    Social,
    Stocks,
    Finance,
    Weather,
    OnlineAndMail,
}

impl WidgetCategory {
    pub const ALL: [WidgetCategory; 12] = [
        WidgetCategory::Clocks,
        WidgetCategory::Productivity,
        WidgetCategory::System,
        WidgetCategory::AppsAndFiles,
        WidgetCategory::MediaAndAudio,
        WidgetCategory::Ai,
        WidgetCategory::Analytics,
        WidgetCategory::Social,
        WidgetCategory::Stocks,
        WidgetCategory::Finance,
        WidgetCategory::Weather,
        WidgetCategory::OnlineAndMail,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            WidgetCategory::Clocks => "Clocks",
            WidgetCategory::Productivity => "Productivity",
            WidgetCategory::System => "System",
            WidgetCategory::AppsAndFiles => "Apps & Files",
            WidgetCategory::MediaAndAudio => "Media & Audio",
            WidgetCategory::Ai => "AI",
            WidgetCategory::Analytics => "Analytics",
            WidgetCategory::Social => "Social",
            WidgetCategory::Stocks => "Stocks",
            WidgetCategory::Finance => "Finance",
            WidgetCategory::Weather => "Weather",
            WidgetCategory::OnlineAndMail => "Online & Mail",
        }
    }

    pub fn icon_glyph(self) -> &'static str {
        match self {
            WidgetCategory::Clocks => "C",
            WidgetCategory::Productivity => "P",
            WidgetCategory::System => "S",
            WidgetCategory::AppsAndFiles => "F",
            WidgetCategory::MediaAndAudio => "M",
            WidgetCategory::Ai => "A",
            WidgetCategory::Analytics => "N",
            WidgetCategory::Social => "G",
            WidgetCategory::Stocks => "$",
            WidgetCategory::Finance => "R",
            WidgetCategory::Weather => "W",
            WidgetCategory::OnlineAndMail => "@",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WidgetMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub category: WidgetCategory,
    pub default_width: f32,
    pub poll_interval_secs: u64,
    pub description: &'static str,
}

#[derive(Debug, Clone)]
pub struct FlyoutRow {
    pub label: String,
    pub sublabel: String,
    pub value_text: String,
    pub progress: Option<f32>,
    pub accent: ColorRgba,
}

#[derive(Debug, Clone)]
pub struct FlyoutCard {
    pub widget_id: String,
    pub title: String,
    pub badge: Option<String>,
    pub rows: Vec<FlyoutRow>,
    pub footer_note: String,
    pub has_refresh: bool,
}

/// Render models for every real-time widget. No static/dummy tiles.
#[derive(Debug, Clone)]
pub enum WidgetRenderModel {
    BatteryPill {
        percent: u8,
        charging: bool,
    },
    MediaPlayerBar {
        playing: bool,
        title: String,
        artist: String,
        /// Dominant album-cover colour (0..1 RGB) when SMTC exposes a thumbnail
        tint: Option<[f32; 3]>,
    },
    WeatherSkyCard {
        condition: String,
        city: String,
        temp_c: f32,
    },
    ClockCard {
        hm: String,
        sec: String,
        date_line: String,
        weekend: bool,
    },
    SliderTile {
        label: String,
        value_percent: u8,
        muted: bool,
        accent: ColorRgba,
        is_brightness: bool,
    },
    QuickToggles {
        wifi_on: bool,
        bt_on: bool,
    },
    DualBars {
        left_label: String,
        left_val: u8,
        right_label: String,
        right_val: u8,
    },
    SparklineCard {
        title: String,
        value: String,
        samples: Vec<f32>,
        accent: ColorRgba,
    },
    BarMetric {
        label: String,
        value_text: String,
        ratio: f32,
        accent: ColorRgba,
    },
    MetricCard {
        primary: String,
        secondary: String,
        accent: ColorRgba,
    },
    ScreenTimeCard {
        total_text: String,
        hourly_bars: [f32; 12],
    },
    TimerCard {
        title: String,
        subtitle: String,
        time_display: String,
        running: bool,
        accent: ColorRgba,
    },
    TodoSummary {
        remaining: usize,
        items: Vec<(String, bool)>,
    },
    NotePreview {
        title: String,
        excerpt: String,
    },
    AppDockPlaceholder,
}

#[derive(Debug, Clone)]
pub enum WidgetAction {
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    SetVolume(f32),
    ToggleMute,
    SetBrightness(f32),
    ToggleWifi,
    ToggleBluetooth,
    TogglePomodoro,
    ToggleStopwatch,
    OpenFlyout(String),
    LaunchStartMenu,
    ActivateApp(usize),
}
