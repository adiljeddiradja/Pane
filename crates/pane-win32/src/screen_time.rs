use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Local, Timelike};
use pane_core::{AppConfig, ScreenTimeAppStat, ScreenTimeSnapshot};
use serde::{Deserialize, Serialize};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::apps::query_process_exe_path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct DailyLog {
    date: String,
    total_seconds: u64,
    hourly_seconds: Vec<u32>,
    per_app: BTreeMap<String, u64>,
}

pub struct ScreenTimeTracker {
    log: DailyLog,
    ticks_since_save: u32,
}

impl ScreenTimeTracker {
    pub fn new() -> Self {
        let today = Local::now().format("%Y%m%d").to_string();
        let path = Self::path_for_date(&today);
        let log = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<DailyLog>(&b).ok())
            .filter(|l| l.date == today && l.hourly_seconds.len() == 24)
            .unwrap_or_else(|| DailyLog {
                date: today,
                total_seconds: 0,
                hourly_seconds: vec![0; 24],
                per_app: BTreeMap::new(),
            });
        Self {
            log,
            ticks_since_save: 0,
        }
    }

    fn path_for_date(date: &str) -> PathBuf {
        AppConfig::data_dir().join(format!("screentime_{date}.json"))
    }

    pub fn record_interval(&mut self, delta_secs: u64) -> ScreenTimeSnapshot {
        let now = Local::now();
        let today = now.format("%Y%m%d").to_string();
        if self.log.date != today {
            self.save();
            self.log = DailyLog {
                date: today,
                total_seconds: 0,
                hourly_seconds: vec![0; 24],
                per_app: BTreeMap::new(),
            };
        }

        let fg = unsafe { GetForegroundWindow() };
        if !fg.0.is_null() {
            if let Some(exe) = query_process_exe_path(fg) {
                let name = Path::new(&exe)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Desktop")
                    .to_string();
                self.log.total_seconds = self.log.total_seconds.saturating_add(delta_secs);
                let hr = (now.hour() as usize).min(23);
                self.log.hourly_seconds[hr] =
                    self.log.hourly_seconds[hr].saturating_add(delta_secs as u32);
                *self.log.per_app.entry(name).or_insert(0) += delta_secs;
            }
        }

        self.ticks_since_save += 1;
        if self.ticks_since_save >= 15 {
            self.ticks_since_save = 0;
            self.save();
        }

        self.snapshot()
    }

    pub fn snapshot(&self) -> ScreenTimeSnapshot {
        let mut hourly = [0u32; 24];
        for (i, v) in self.log.hourly_seconds.iter().take(24).enumerate() {
            hourly[i] = *v;
        }
        let mut top_apps: Vec<ScreenTimeAppStat> = self
            .log
            .per_app
            .iter()
            .map(|(k, &v)| ScreenTimeAppStat {
                app_name: k.clone(),
                seconds: v,
            })
            .collect();
        top_apps.sort_by(|a, b| b.seconds.cmp(&a.seconds));
        top_apps.truncate(6);

        ScreenTimeSnapshot {
            total_seconds_today: self.log.total_seconds,
            hourly_seconds: hourly,
            top_apps,
        }
    }

    pub fn save(&self) {
        let path = Self::path_for_date(&self.log.date);
        if let Some(p) = path.parent() {
            let _ = fs::create_dir_all(p);
        }
        if let Ok(bytes) = serde_json::to_vec(&self.log) {
            let _ = fs::write(path, bytes);
        }
    }
}
