use pane_core::{WidgetCategory, WidgetMeta};

/// 100% real-time widget catalog — zero dummy/static placeholder tiles.
pub fn all_widgets() -> &'static [WidgetMeta] {
    static CATALOG: &[WidgetMeta] = &[
        WidgetMeta { id: "apps.dock_bar", name: "Apps & Start", category: WidgetCategory::AppsAndFiles, default_width: 240.0, poll_interval_secs: 1, description: "Start button, pinned & running apps with magnification" },
        WidgetMeta { id: "media.player", name: "Music Player", category: WidgetCategory::MediaAndAudio, default_width: 196.0, poll_interval_secs: 1, description: "Real-time SMTC Now Playing with Prev/Play/Next" },
        WidgetMeta { id: "wth.card", name: "Weather", category: WidgetCategory::Weather, default_width: 172.0, poll_interval_secs: 600, description: "Live Open-Meteo weather with hourly & 7-day popover" },
        WidgetMeta { id: "clock.calendar", name: "Clock & Calendar", category: WidgetCategory::Clocks, default_width: 128.0, poll_interval_secs: 1, description: "Live clock & date with interactive monthly calendar" },
        WidgetMeta { id: "sys.cpu_ram", name: "CPU & RAM", category: WidgetCategory::System, default_width: 108.0, poll_interval_secs: 2, description: "Live CPU & RAM gauges + system monitor popover" },
        WidgetMeta { id: "sys.net_chart", name: "Network Speed", category: WidgetCategory::System, default_width: 122.0, poll_interval_secs: 2, description: "Live Upload/Download KB/s sparkline" },
        WidgetMeta { id: "sys.disk_space", name: "Disk Space (C:)", category: WidgetCategory::System, default_width: 116.0, poll_interval_secs: 30, description: "Real C:\\ drive usage in GB" },
        WidgetMeta { id: "sys.cpu_chart", name: "CPU Sparkline", category: WidgetCategory::System, default_width: 114.0, poll_interval_secs: 2, description: "Real-time CPU usage sparkline" },
        WidgetMeta { id: "sys.ram_chart", name: "RAM Sparkline", category: WidgetCategory::System, default_width: 114.0, poll_interval_secs: 2, description: "Real-time memory sparkline" },
        WidgetMeta { id: "sys.quick_toggles", name: "Wi-Fi & Bluetooth", category: WidgetCategory::System, default_width: 128.0, poll_interval_secs: 5, description: "Quick Wi-Fi & Bluetooth toggles" },
        WidgetMeta { id: "media.volume_slider", name: "Volume Slider", category: WidgetCategory::MediaAndAudio, default_width: 156.0, poll_interval_secs: 1, description: "Real WASAPI master volume slider" },
        WidgetMeta { id: "sys.battery", name: "Battery", category: WidgetCategory::System, default_width: 46.0, poll_interval_secs: 5, description: "Real battery % and charging state" },
        WidgetMeta { id: "sys.brightness", name: "Brightness", category: WidgetCategory::System, default_width: 140.0, poll_interval_secs: 5, description: "Real DDC/CI monitor brightness slider" },
        WidgetMeta { id: "prod.screen_time", name: "Screen Time", category: WidgetCategory::Productivity, default_width: 162.0, poll_interval_secs: 5, description: "Real local screen time & hourly chart" },
        WidgetMeta { id: "prod.pomodoro", name: "Pomodoro Timer", category: WidgetCategory::Productivity, default_width: 138.0, poll_interval_secs: 1, description: "Interactive 25/5 focus timer" },
        WidgetMeta { id: "prod.stopwatch", name: "Stopwatch", category: WidgetCategory::Productivity, default_width: 120.0, poll_interval_secs: 1, description: "Interactive elapsed stopwatch" },
        WidgetMeta { id: "prod.todos", name: "Todos", category: WidgetCategory::Productivity, default_width: 152.0, poll_interval_secs: 0, description: "Interactive local checklist" },
        WidgetMeta { id: "prod.notes", name: "Notes", category: WidgetCategory::Productivity, default_width: 148.0, poll_interval_secs: 0, description: "Local daily notes preview" },
    ];
    CATALOG
}

pub fn find_widget_meta(id: &str) -> Option<&'static WidgetMeta> {
    all_widgets().iter().find(|w| w.id == id)
}
