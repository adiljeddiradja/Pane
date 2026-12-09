use std::sync::Arc;
use std::time::Instant;

use crate::animation::AnimationClock;
use crate::config::AppConfig;
use crate::layout::{DockLayout, HitTarget};
use crate::theme::ColorRgba;
use crate::widget_trait::WidgetCategory;

#[derive(Debug, Clone, Default)]
pub struct DirtyFlags {
    pub layout: bool,
    pub render: bool,
    pub backdrop: bool,
}

impl DirtyFlags {
    pub fn all() -> Self {
        Self {
            layout: true,
            render: true,
            backdrop: true,
        }
    }

    pub fn clear(&mut self) {
        self.layout = false;
        self.render = false;
        self.backdrop = false;
    }
}

#[derive(Debug, Clone)]
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    pub bgra_premul: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub name: String,
    pub exe_path: String,
    pub hwnd: isize,
    pub is_pinned: bool,
    pub is_running: bool,
    pub is_active: bool,
    pub icon: Option<Arc<IconRgba>>,
    /// Unread count parsed from a leading `(N)` in the window title (0 = none)
    pub badge: u32,
    /// All open top-level windows belonging to this app: `(hwnd_raw, title)`.
    pub windows: Vec<(isize, String)>,
}

#[derive(Debug, Clone)]
pub struct TrayAppEntry {
    pub name: String,
    pub exe_path: String,
    pub hwnd: isize,
    pub icon: Option<Arc<IconRgba>>,
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub cpu_temp_c: f32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub battery_percent: u8,
    pub battery_charging: bool,
    pub brightness_percent: u8,
    pub wifi_enabled: bool,
    pub bluetooth_enabled: bool,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub net_history: Vec<f32>,
}

impl Default for SystemSnapshot {
    fn default() -> Self {
        Self {
            cpu_percent: 0,
            ram_percent: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 16.0,
            disk_used_gb: 0.0,
            disk_total_gb: 512.0,
            cpu_temp_c: 45.0,
            net_down_kbps: 0.0,
            net_up_kbps: 0.0,
            battery_percent: 100,
            battery_charging: true,
            brightness_percent: 70,
            wifi_enabled: true,
            bluetooth_enabled: true,
            cpu_history: vec![0.05; 16],
            ram_history: vec![0.30; 16],
            net_history: vec![0.02; 16],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MediaSnapshot {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub volume_percent: u8,
    pub muted: bool,
    pub device_name: String,
    pub tint: Option<[f32; 3]>,
    /// 48x48 downscaled album cover (premultiplied BGRA) for the Dynamic Island
    pub cover: Option<Arc<IconRgba>>,
    pub position_secs: f32,
    pub duration_secs: f32,
}

#[derive(Debug, Clone)]
pub struct ScreenTimeAppStat {
    pub app_name: String,
    pub seconds: u64,
}

#[derive(Debug, Clone)]
pub struct ScreenTimeSnapshot {
    pub total_seconds_today: u64,
    pub hourly_seconds: [u32; 24],
    pub top_apps: Vec<ScreenTimeAppStat>,
}

impl Default for ScreenTimeSnapshot {
    fn default() -> Self {
        Self {
            total_seconds_today: 0,
            hourly_seconds: [0; 24],
            top_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HourlyWeather {
    pub hour_label: String,
    pub temp_c: f32,
    pub condition: String,
}

#[derive(Debug, Clone)]
pub struct DailyWeather {
    pub day_label: String,
    pub min_c: f32,
    pub max_c: f32,
    pub condition: String,
}

#[derive(Debug, Clone)]
pub struct WeatherForecast {
    pub temp_c: f32,
    pub high_c: f32,
    pub low_c: f32,
    pub humidity_percent: u8,
    pub condition: String,
    pub hourly: Vec<HourlyWeather>,
    pub daily: Vec<DailyWeather>,
    pub loaded: bool,
}

impl Default for WeatherForecast {
    fn default() -> Self {
        Self {
            temp_c: 28.0,
            high_c: 31.0,
            low_c: 24.0,
            humidity_percent: 68,
            condition: "Fetching...".to_string(),
            hourly: Vec::new(),
            daily: Vec::new(),
            loaded: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StartEntry {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub connected: bool,
    pub saved: bool,
}

#[derive(Debug, Clone)]
pub struct BtDevice {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub address: u64,
}

#[derive(Debug, Clone)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopoverKind {
    Weather,
    Calendar { year: i32, month: u32 },
    SystemMonitor,
    Media,
    ScreenTime,
    Start,
    Wifi,
    Bluetooth,
    AudioOutput,
    ControlPanel,
    TrayOverflow,
    Clipboard,
    QuickNote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlyoutKind {
    None,
    WidgetCard(String),
}

#[derive(Debug, Clone)]
pub enum DragPayload {
    DockWidget(usize),
    PickerWidget(String),
    RepositionDock,
}

#[derive(Debug, Clone)]
pub struct DragState {
    pub payload: DragPayload,
    pub start_x: f32,
    pub start_y: f32,
    pub current_x: f32,
    pub current_y: f32,
}

pub struct DockState {
    pub config: AppConfig,
    pub layout: DockLayout,
    pub dirty: DirtyFlags,
    pub animations: AnimationClock,
    pub apps: Vec<AppEntry>,
    pub system: SystemSnapshot,
    pub media: MediaSnapshot,
    pub screen_time: ScreenTimeSnapshot,
    pub weather: WeatherForecast,
    pub hover_target: HitTarget,
    pub edit_mode: bool,
    pub customizer_open: bool,
    pub picker_category: Option<WidgetCategory>,
    pub picker_search: String,
    pub active_popover: Option<PopoverKind>,
    pub calendar_input: String,
    pub calendar_input_active: bool,
    pub start_query: String,
    pub start_selected: usize,
    pub start_hovered: Option<usize>,
    pub cp_hovered: Option<u8>,
    pub cp_pressed: Option<u8>,
    pub desktop_zen: bool,
    pub start_index: Vec<StartEntry>,
    pub wifi_networks: Vec<WifiNetwork>,
    pub wifi_scanning: bool,
    pub wifi_busy_ssid: Option<String>,
    pub bt_devices: Vec<BtDevice>,
    pub bt_scanning: bool,
    pub bt_busy_addr: Option<u64>,
    pub audio_devices: Vec<AudioDevice>,
    pub tray_apps: Vec<TrayAppEntry>,
    pub clipboard_history: Vec<String>,
    pub clipboard_copied_idx: Option<(usize, Instant)>,
    pub wallpaper_accent: Option<ColorRgba>,
    pub quick_note_input: String,
    /// (power action, armed-at): destructive actions need a second click within 3s
    pub power_armed: Option<(u8, Instant)>,
    pub media_updated: Instant,
    pub file_shelf: Vec<String>,
    pub slider_drag: Option<usize>,
    pub drag: Option<DragState>,
    pub hidden_by_fullscreen: bool,
    pub user_hidden: bool,
}

impl DockState {
    pub fn new(config: AppConfig) -> Self {
        let mut media = MediaSnapshot::default();
        media.device_name = "Speakers".to_string();
        media.volume_percent = 50;

        Self {
            config,
            layout: DockLayout::default(),
            dirty: DirtyFlags::all(),
            animations: AnimationClock::default(),
            apps: Vec::new(),
            system: SystemSnapshot::default(),
            media,
            screen_time: ScreenTimeSnapshot::default(),
            weather: WeatherForecast::default(),
            hover_target: HitTarget::None,
            edit_mode: false,
            customizer_open: false,
            picker_category: None,
            picker_search: String::new(),
            active_popover: None,
            calendar_input: String::new(),
            calendar_input_active: false,
            start_query: String::new(),
            start_selected: 0,
            start_hovered: None,
            cp_hovered: None,
            cp_pressed: None,
            desktop_zen: false,
            start_index: Vec::new(),
            wifi_networks: Vec::new(),
            wifi_scanning: false,
            wifi_busy_ssid: None,
            bt_devices: Vec::new(),
            bt_scanning: false,
            bt_busy_addr: None,
            audio_devices: Vec::new(),
            tray_apps: Vec::new(),
            clipboard_history: Vec::new(),
            clipboard_copied_idx: None,
            wallpaper_accent: None,
            quick_note_input: String::new(),
            power_armed: None,
            media_updated: Instant::now(),
            file_shelf: Vec::new(),
            slider_drag: None,
            drag: None,
            hidden_by_fullscreen: false,
            user_hidden: false,
        }
    }

    pub fn is_dock_visible(&self) -> bool {
        !self.user_hidden
    }
}
