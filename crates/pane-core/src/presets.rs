use crate::config::{AppConfig, WidgetPlacement};
use crate::desktop_widgets::{DesktopWidgetKind, DesktopWidgetsConfig};
use crate::pet::PetHabitat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    DefaultEcosystem,
    CleanProductivity,
    TelemetryPro,
    ZenFocus,
}

impl LayoutPreset {
    pub const ALL: [LayoutPreset; 4] = [
        LayoutPreset::DefaultEcosystem,
        LayoutPreset::CleanProductivity,
        LayoutPreset::TelemetryPro,
        LayoutPreset::ZenFocus,
    ];

    pub fn id(self) -> &'static str {
        match self {
            LayoutPreset::DefaultEcosystem => "default",
            LayoutPreset::CleanProductivity => "productivity",
            LayoutPreset::TelemetryPro => "telemetry",
            LayoutPreset::ZenFocus => "zen",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            LayoutPreset::DefaultEcosystem => "Default Ecosystem",
            LayoutPreset::CleanProductivity => "Clean Productivity",
            LayoutPreset::TelemetryPro => "Telemetry Pro",
            LayoutPreset::ZenFocus => "Zen Focus",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            LayoutPreset::DefaultEcosystem => "Dock + Dynamic Island + Pani on Dock + standard widgets",
            LayoutPreset::CleanProductivity => "Minimal Dock + Calendar & Todos + Pani on Dynamic Island",
            LayoutPreset::TelemetryPro => "Full Dock + CPU, RAM, Network & Weather telemetry active",
            LayoutPreset::ZenFocus => "Auto-Hide Dock + Desktop Widgets hidden + Pani quiet sleep",
        }
    }

    pub fn apply(self, config: &mut AppConfig, desktop_cfg: &mut DesktopWidgetsConfig) {
        config.active_preset = Some(self.id().to_string());
        match self {
            LayoutPreset::DefaultEcosystem => {
                config.auto_hide = false;
                config.island_enabled = true;
                config.dock_widgets = vec![
                    WidgetPlacement::new("wth.card"),
                    WidgetPlacement::new("clock.calendar"),
                    WidgetPlacement::new("apps.dock_bar"),
                    WidgetPlacement::new("sys.cpu_ram"),
                    WidgetPlacement::new("sys.net_chart"),
                ];
                config.pet.enabled = true;
                config.pet.habitat = PetHabitat::DockPerch;
                config.pet.sleep = false;
                desktop_cfg.zen_mode = false;
                for w in &mut desktop_cfg.widgets {
                    w.enabled = matches!(
                        w.kind,
                        DesktopWidgetKind::GiantClock
                            | DesktopWidgetKind::WeatherCard
                            | DesktopWidgetKind::MonthlyCalendar
                    );
                }
            }
            LayoutPreset::CleanProductivity => {
                config.auto_hide = false;
                config.island_enabled = true;
                config.dock_widgets = vec![
                    WidgetPlacement::new("clock.calendar"),
                    WidgetPlacement::new("apps.dock_bar"),
                    WidgetPlacement::new("prod.pomodoro"),
                    WidgetPlacement::new("prod.todos"),
                ];
                config.pet.enabled = true;
                config.pet.habitat = PetHabitat::IslandPerch;
                config.pet.sleep = false;
                desktop_cfg.zen_mode = false;
                for w in &mut desktop_cfg.widgets {
                    w.enabled = matches!(
                        w.kind,
                        DesktopWidgetKind::GiantClock
                            | DesktopWidgetKind::MonthlyCalendar
                            | DesktopWidgetKind::StickyNotes
                    );
                }
            }
            LayoutPreset::TelemetryPro => {
                config.auto_hide = false;
                config.island_enabled = true;
                config.dock_widgets = vec![
                    WidgetPlacement::new("wth.card"),
                    WidgetPlacement::new("clock.calendar"),
                    WidgetPlacement::new("apps.dock_bar"),
                    WidgetPlacement::new("prod.screen_time"),
                    WidgetPlacement::new("sys.net_chart"),
                    WidgetPlacement::new("sys.cpu_ram"),
                ];
                config.pet.enabled = true;
                config.pet.habitat = PetHabitat::DockPerch;
                config.pet.sleep = false;
                desktop_cfg.zen_mode = false;
                for w in &mut desktop_cfg.widgets {
                    w.enabled = true;
                }
            }
            LayoutPreset::ZenFocus => {
                config.auto_hide = true;
                config.island_enabled = true;
                config.dock_widgets = vec![
                    WidgetPlacement::new("apps.dock_bar"),
                    WidgetPlacement::new("clock.calendar"),
                ];
                config.pet.enabled = true;
                config.pet.sleep = true;
                desktop_cfg.zen_mode = true;
            }
        }
    }
}
