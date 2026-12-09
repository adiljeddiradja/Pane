use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::theme::DockTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockEdge {
    Bottom,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockSize {
    Small,
    Medium,
    Large,
}

impl DockSize {
    pub const ALL: [DockSize; 3] = [DockSize::Small, DockSize::Medium, DockSize::Large];

    pub fn display_name(self) -> &'static str {
        match self {
            DockSize::Small => "Small",
            DockSize::Medium => "Medium",
            DockSize::Large => "Large",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskbarMode {
    HideCompletely,
    AutoHide,
    KeepNative,
}

impl TaskbarMode {
    pub fn display_name(self) -> &'static str {
        match self {
            TaskbarMode::HideCompletely => "Replace Taskbar (Hide)",
            TaskbarMode::AutoHide => "Auto-Hide Taskbar",
            TaskbarMode::KeepNative => "Keep Native Taskbar",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorMode {
    PrimaryOnly,
    FollowActive,
    AllMonitors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FullscreenBehavior {
    AutoRetreat,
    KeepVisible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetPlacement {
    pub id: String,
    #[serde(default)]
    pub instance_key: String,
}

impl WidgetPlacement {
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            instance_key: id.clone(),
            id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteEntry {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    /// `YYYY-MM-DD`
    pub date: String,
    /// `HH:MM`
    pub time: String,
    pub title: String,
    /// Index into the 5-colour category palette
    pub color: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedApp {
    pub name: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub schema_version: u32,
    pub edge: DockEdge,
    pub theme: DockTheme,
    pub size: DockSize,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f32,
    pub taskbar_mode: TaskbarMode,
    pub reserve_work_area: bool,
    pub monitor_mode: MonitorMode,
    pub fullscreen_behavior: FullscreenBehavior,
    #[serde(default = "default_true")]
    pub launch_at_startup: bool,
    pub locked: bool,
    #[serde(default = "default_true")]
    pub auto_hide: bool,
    #[serde(default = "default_true")]
    pub island_enabled: bool,
    #[serde(default = "default_true")]
    pub adaptive_wallpaper_tint: bool,
    #[serde(default)]
    pub active_preset: Option<String>,
    pub hotkey_toggle_dock: String,
    pub hotkey_open_picker: String,
    pub weather_city: String,
    pub weather_lat: f64,
    pub weather_lon: f64,
    pub currency_from: String,
    pub currency_to: String,
    pub currency_amount: f64,
    pub stock_symbol: String,
    pub pomodoro_focus_mins: u32,
    pub pomodoro_break_mins: u32,
    pub todos: Vec<TodoItem>,
    pub note: NoteEntry,
    #[serde(default)]
    pub events: Vec<CalendarEvent>,
    #[serde(default)]
    pub pinned_apps: Vec<PinnedApp>,
    #[serde(default)]
    pub pet: crate::pet::PetConfig,
    #[serde(default)]
    pub unpinned_apps: Vec<String>,
    pub dock_widgets: Vec<WidgetPlacement>,
    #[serde(default)]
    pub encrypted_secrets: BTreeMap<String, String>,
}

fn default_true() -> bool {
    true
}

fn default_glass_opacity() -> f32 {
    0.38
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: 4,
            edge: DockEdge::Bottom,
            theme: DockTheme::LiquidGlass,
            size: DockSize::Medium,
            glass_opacity: 0.38,
            taskbar_mode: TaskbarMode::HideCompletely,
            reserve_work_area: false,
            monitor_mode: MonitorMode::PrimaryOnly,
            fullscreen_behavior: FullscreenBehavior::AutoRetreat,
            launch_at_startup: true,
            locked: false,
            auto_hide: true,
            island_enabled: true,
            adaptive_wallpaper_tint: true,
            active_preset: Some("default".to_string()),
            hotkey_toggle_dock: "Alt+Space".to_string(),
            hotkey_open_picker: "Ctrl+Alt+W".to_string(),
            weather_city: "Jakarta".to_string(),
            weather_lat: -6.2088,
            weather_lon: 106.8456,
            currency_from: "USD".to_string(),
            currency_to: "IDR".to_string(),
            currency_amount: 100.0,
            stock_symbol: "NVDA".to_string(),
            pomodoro_focus_mins: 25,
            pomodoro_break_mins: 5,
            todos: vec![
                TodoItem {
                    id: 1,
                    text: "Check today's schedule".to_string(),
                    done: false,
                },
                TodoItem {
                    id: 2,
                    text: "Review project milestones".to_string(),
                    done: false,
                },
            ],
            note: NoteEntry {
                title: "Today's Notes".to_string(),
                body: "Click Calendar to plan your day.".to_string(),
            },
            // 100% real-time widgets matching dock video.mp4 — zero dummy data
            dock_widgets: vec![
                WidgetPlacement::new("apps.dock_bar"),
                WidgetPlacement::new("media.player"),
                WidgetPlacement::new("wth.card"),
                WidgetPlacement::new("clock.calendar"),
                WidgetPlacement::new("sys.cpu_ram"),
                WidgetPlacement::new("sys.quick_toggles"),
                WidgetPlacement::new("media.volume_slider"),
                WidgetPlacement::new("sys.battery"),
            ],
            events: Vec::new(),
            pinned_apps: Vec::new(),
            pet: crate::pet::PetConfig::default(),
            unpinned_apps: Vec::new(),
            encrypted_secrets: BTreeMap::new(),
        }
    }
}

impl AppConfig {
    /// Stores config cleanly at `%APPDATA%\pane\config.json`
    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("pane")
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn load_or_default() -> Self {
        let path = Self::config_path();
        let bytes = fs::read(&path).or_else(|_| {
            // Migrate existing config from old %APPDATA%\lumabar\config.json if present
            let legacy = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("lumabar")
                .join("config.json");
            fs::read(legacy)
        });
        if let Ok(bytes) = bytes {
            if let Ok(mut cfg) = serde_json::from_slice::<Self>(&bytes) {
                if cfg.schema_version >= 2 {
                    if cfg.schema_version < 4 {
                        cfg.glass_opacity = 0.38;
                        cfg.schema_version = 4;
                        let _ = cfg.save_atomic();
                    }
                    return cfg;
                }
            }
        }
        let default_cfg = Self::default();
        let _ = default_cfg.save_atomic();
        default_cfg
    }

    pub fn save_atomic(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp_path = path.with_extension("json.tmp");
        let payload = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(&tmp_path, payload)?;
        replace_file_atomic(&tmp_path, &path)?;
        Ok(())
    }
}

fn replace_file_atomic(src: &Path, dst: &Path) -> std::io::Result<()> {
    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    fs::rename(src, dst)
}
