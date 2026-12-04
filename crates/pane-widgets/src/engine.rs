use chrono::{Datelike, Local};
use pane_core::{ColorRgba, DockState, WidgetRenderModel};

use crate::timers::ProductivityTimers;

pub struct WidgetEngine {
    pub timers: ProductivityTimers,
}

impl WidgetEngine {
    pub fn new(focus_mins: u32) -> Self {
        Self {
            timers: ProductivityTimers::new(focus_mins),
        }
    }

    /// Produces a render model from live system/API data for every widget. No dummy values.
    pub fn build_render_model(&self, widget_id: &str, state: &DockState) -> WidgetRenderModel {
        let now = Local::now();
        let sys = &state.system;
        let media = &state.media;
        let blue = ColorRgba::hex_rgb(0x0A84FF, 1.0);

        match widget_id {
            "apps.dock_bar" => WidgetRenderModel::AppDockPlaceholder,

            "media.player" => WidgetRenderModel::MediaPlayerBar {
                playing: media.playing,
                title: media.title.clone(),
                artist: media.artist.clone(),
                tint: media.tint,
            },

            "wth.card" => WidgetRenderModel::WeatherSkyCard {
                condition: state.weather.condition.clone(),
                city: state.config.weather_city.clone(),
                temp_c: state.weather.temp_c,
            },

            "clock.calendar" => WidgetRenderModel::ClockCard {
                hm: now.format("%H:%M").to_string(),
                sec: now.format(":%S").to_string(),
                date_line: now.format("%a %d %b").to_string(),
                weekend: matches!(now.weekday(), chrono::Weekday::Sun | chrono::Weekday::Sat),
            },

            "sys.cpu_ram" => WidgetRenderModel::DualBars {
                left_label: "CPU".to_string(),
                left_val: sys.cpu_percent,
                right_label: "RAM".to_string(),
                right_val: sys.ram_percent,
            },

            "sys.cpu_chart" => WidgetRenderModel::SparklineCard {
                title: "CPU".to_string(),
                value: format!("{}%", sys.cpu_percent),
                samples: sys.cpu_history.clone(),
                accent: blue,
            },

            "sys.ram_chart" => WidgetRenderModel::SparklineCard {
                title: "RAM".to_string(),
                value: format!("{:.1}G", sys.ram_used_gb),
                samples: sys.ram_history.clone(),
                accent: ColorRgba::hex_rgb(0x30D158, 1.0),
            },

            "sys.net_chart" => WidgetRenderModel::SparklineCard {
                title: "NET".to_string(),
                value: format!("{:.1}K", sys.net_down_kbps),
                samples: sys.net_history.clone(),
                accent: ColorRgba::hex_rgb(0xBF5AF2, 1.0),
            },

            "sys.disk_space" => {
                let ratio = if sys.disk_total_gb > 0.1 {
                    (sys.disk_used_gb / sys.disk_total_gb).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                WidgetRenderModel::BarMetric {
                    label: "Disk C:".to_string(),
                    value_text: format!("{:.0} GB", sys.disk_used_gb),
                    ratio,
                    accent: ColorRgba::hex_rgb(0x64D2FF, 1.0),
                }
            }

            "sys.quick_toggles" => WidgetRenderModel::QuickToggles {
                wifi_on: sys.wifi_enabled,
                bt_on: sys.bluetooth_enabled,
            },

            "media.volume_slider" => WidgetRenderModel::SliderTile {
                label: if media.device_name.is_empty() {
                    "Speakers".to_string()
                } else {
                    media.device_name.clone()
                },
                value_percent: media.volume_percent,
                muted: media.muted,
                accent: blue,
                is_brightness: false,
            },

            "sys.battery" => WidgetRenderModel::BatteryPill {
                percent: sys.battery_percent,
                charging: sys.battery_charging,
            },

            "sys.brightness" => WidgetRenderModel::SliderTile {
                label: "Brightness".to_string(),
                value_percent: sys.brightness_percent,
                muted: false,
                accent: ColorRgba::hex_rgb(0xF8FAFC, 0.95),
                is_brightness: true,
            },

            "prod.screen_time" => {
                let secs = state.screen_time.total_seconds_today;
                let h = secs / 3600;
                let m = (secs % 3600) / 60;
                let max_b = state
                    .screen_time
                    .hourly_seconds
                    .iter()
                    .copied()
                    .max()
                    .unwrap_or(60)
                    .max(60) as f32;
                let mut bars = [0.06f32; 12];
                for (i, bar) in bars.iter_mut().enumerate() {
                    let pair = state.screen_time.hourly_seconds[i * 2]
                        + state.screen_time.hourly_seconds[i * 2 + 1];
                    *bar = (pair as f32 / (max_b * 1.5)).clamp(0.06, 1.0);
                }
                WidgetRenderModel::ScreenTimeCard {
                    total_text: format!("{h}h {m:02}m"),
                    hourly_bars: bars,
                }
            }

            "prod.pomodoro" => WidgetRenderModel::TimerCard {
                title: if self.timers.pomo_is_break {
                    "Break".to_string()
                } else {
                    "Focus".to_string()
                },
                subtitle: format!("{}/4", self.timers.pomo_session),
                time_display: ProductivityTimers::format_mm_ss(self.timers.pomo_remaining_secs),
                running: self.timers.pomo_running,
                accent: ColorRgba::hex_rgb(0xFF453A, 1.0),
            },

            "prod.stopwatch" => WidgetRenderModel::TimerCard {
                title: "Stopwatch".to_string(),
                subtitle: String::new(),
                time_display: ProductivityTimers::format_mm_ss(self.timers.sw_elapsed_secs),
                running: self.timers.sw_running,
                accent: ColorRgba::hex_rgb(0xFF9F0A, 1.0),
            },

            "prod.todos" => {
                let remaining = state.config.todos.iter().filter(|t| !t.done).count();
                let items = state
                    .config
                    .todos
                    .iter()
                    .map(|t| (t.text.clone(), t.done))
                    .collect();
                WidgetRenderModel::TodoSummary { remaining, items }
            }

            "prod.notes" => WidgetRenderModel::NotePreview {
                title: state.config.note.title.clone(),
                excerpt: state.config.note.body.clone(),
            },

            _ => WidgetRenderModel::MetricCard {
                primary: format!("{}%", sys.cpu_percent),
                secondary: "System".to_string(),
                accent: blue,
            },
        }
    }
}
