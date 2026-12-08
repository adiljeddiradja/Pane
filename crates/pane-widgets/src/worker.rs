use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate, Timelike};
use pane_core::{
    AppEntry, AudioDevice, BtDevice, DailyWeather, HourlyWeather, MediaSnapshot, PinnedApp,
    ScreenTimeSnapshot, StartEntry, SystemSnapshot, WeatherForecast, WifiNetwork,
};
use pane_win32::apps::collect_dock_apps;
use pane_win32::audio::{list_output_devices, set_default_output, AudioController};
use pane_win32::bluetooth::{list_paired, set_device_connection};
use pane_win32::http::https_get;
use pane_win32::screen_time::ScreenTimeTracker;
use pane_win32::startmenu::index_start_menu;
use pane_win32::system_info::SystemTelemetry;
use pane_win32::wifi::{connect_wifi, disconnect_wifi, scan_wifi};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Debug, Clone)]
pub enum BackgroundUpdate {
    System(SystemSnapshot),
    Media(MediaSnapshot),
    Apps(Vec<AppEntry>),
    ScreenTime(ScreenTimeSnapshot),
    Weather(WeatherForecast),
    StartIndex(Vec<StartEntry>),
    WifiNetworks(Vec<WifiNetwork>),
    BtDevices(Vec<BtDevice>),
    AudioDevices(Vec<AudioDevice>),
}

#[derive(Debug, Clone)]
pub enum WorkerCommand {
    SetVolume(f32),
    ToggleMute,
    TogglePlayPause,
    SkipNext,
    SkipPrev,
    SetBrightness(u8),
    ToggleWifi,
    ToggleBluetooth,
    RefreshWeather { lat: f64, lon: f64 },
    IndexStartMenu,
    ScanWifi,
    ConnectWifi(String),
    DisconnectWifi,
    ScanBluetooth,
    SetBtConnection { address: u64, connect: bool },
    ListAudioDevices,
    SetAudioOutput(String),
    UpdatePinned {
        pinned: Vec<PinnedApp>,
        unpinned: Vec<String>,
    },
    Shutdown,
}

pub struct WorkerHandle {
    pub cmd_tx: Sender<WorkerCommand>,
    pub update_rx: Receiver<BackgroundUpdate>,
}

impl WorkerHandle {
    pub fn spawn(
        own_hwnd_raw: isize,
        lat: f64,
        lon: f64,
        initial_pinned: Vec<PinnedApp>,
        initial_unpinned: Vec<String>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (update_tx, update_rx) = mpsc::channel::<BackgroundUpdate>();

        let _ = thread::Builder::new()
            .name("pane-bg-worker".to_string())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let mut telemetry = SystemTelemetry::new();
                let mut audio = AudioController::new();
                let mut screen_time = ScreenTimeTracker::new();
                let own_hwnd = HWND(own_hwnd_raw as *mut core::ffi::c_void);
                let mut pinned_apps = initial_pinned;
                let mut unpinned_apps = initial_unpinned;

                // Initial Start Menu index on background thread + pre-warm icons so Start search is 0ms instant
                let start_entries = index_start_menu();
                let _ = update_tx.send(BackgroundUpdate::StartIndex(start_entries.clone()));
                for entry in start_entries.iter().take(48) {
                    let _ = pane_win32::apps::cached_icon(&entry.name.to_lowercase(), 0, &entry.path);
                }

                let mut last_sys = Instant::now() - Duration::from_secs(10);
                let mut last_apps = Instant::now() - Duration::from_secs(10);
                let mut last_st = Instant::now();
                let mut last_weather = Instant::now() - Duration::from_secs(600);
                let mut cur_lat = lat;
                let mut cur_lon = lon;
                let wifi_busy = Arc::new(AtomicBool::new(false));
                let bt_busy = Arc::new(AtomicBool::new(false));

                loop {
                    match cmd_rx.recv_timeout(Duration::from_millis(500)) {
                        Ok(WorkerCommand::SetVolume(v)) => {
                            audio.set_volume(v);
                            let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                        }
                        Ok(WorkerCommand::ToggleMute) => {
                            audio.toggle_mute();
                            let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                        }
                        Ok(WorkerCommand::TogglePlayPause) => {
                            audio.toggle_play_pause();
                            thread::sleep(Duration::from_millis(120));
                            let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                        }
                        Ok(WorkerCommand::SkipNext) => {
                            audio.skip_next();
                            thread::sleep(Duration::from_millis(150));
                            let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                        }
                        Ok(WorkerCommand::SkipPrev) => {
                            audio.skip_prev();
                            thread::sleep(Duration::from_millis(150));
                            let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                        }
                        Ok(WorkerCommand::SetBrightness(p)) => {
                            // Coalesce queued slider drags so we always apply the latest brightness immediately
                            let mut latest = p;
                            while let Ok(WorkerCommand::SetBrightness(next_p)) = cmd_rx.try_recv() {
                                latest = next_p;
                            }
                            telemetry.set_brightness(latest);
                            let _ = update_tx.send(BackgroundUpdate::System(telemetry.poll()));
                        }
                        Ok(WorkerCommand::ToggleWifi) => {
                            telemetry.toggle_wifi();
                            let _ = update_tx.send(BackgroundUpdate::System(telemetry.poll()));
                        }
                        Ok(WorkerCommand::ToggleBluetooth) => {
                            telemetry.toggle_bluetooth();
                            let _ = update_tx.send(BackgroundUpdate::System(telemetry.poll()));
                            if !bt_busy.swap(true, Ordering::SeqCst) {
                                let tx = update_tx.clone();
                                let flag = bt_busy.clone();
                                let _ = thread::Builder::new().name("pane-bt-scan".into()).spawn(move || {
                                    unsafe {
                                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                                    }
                                    let devs = list_paired();
                                    let _ = tx.send(BackgroundUpdate::BtDevices(devs));
                                    flag.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        Ok(WorkerCommand::RefreshWeather { lat, lon }) => {
                            cur_lat = lat;
                            cur_lon = lon;
                            if let Some(fc) = fetch_open_meteo(cur_lat, cur_lon) {
                                let _ = update_tx.send(BackgroundUpdate::Weather(fc));
                            }
                            last_weather = Instant::now();
                        }
                        Ok(WorkerCommand::IndexStartMenu) => {
                            let _ = update_tx.send(BackgroundUpdate::StartIndex(index_start_menu()));
                        }
                        Ok(WorkerCommand::ScanWifi) => {
                            if !wifi_busy.swap(true, Ordering::SeqCst) {
                                let tx = update_tx.clone();
                                let flag = wifi_busy.clone();
                                let _ = thread::Builder::new().name("pane-wifi-scan".into()).spawn(move || {
                                    let nets = scan_wifi();
                                    let _ = tx.send(BackgroundUpdate::WifiNetworks(nets));
                                    flag.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        Ok(WorkerCommand::ConnectWifi(ssid)) => {
                            if !wifi_busy.swap(true, Ordering::SeqCst) {
                                let tx = update_tx.clone();
                                let flag = wifi_busy.clone();
                                let _ = thread::Builder::new().name("pane-wifi-conn".into()).spawn(move || {
                                    let _ = connect_wifi(&ssid);
                                    thread::sleep(Duration::from_millis(650));
                                    let nets = pane_win32::wifi::scan_wifi_ex(false);
                                    let _ = tx.send(BackgroundUpdate::WifiNetworks(nets));
                                    flag.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        Ok(WorkerCommand::DisconnectWifi) => {
                            if !wifi_busy.swap(true, Ordering::SeqCst) {
                                let tx = update_tx.clone();
                                let flag = wifi_busy.clone();
                                let _ = thread::Builder::new().name("pane-wifi-disc".into()).spawn(move || {
                                    let _ = disconnect_wifi();
                                    thread::sleep(Duration::from_millis(450));
                                    let nets = pane_win32::wifi::scan_wifi_ex(false);
                                    let _ = tx.send(BackgroundUpdate::WifiNetworks(nets));
                                    flag.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        Ok(WorkerCommand::ScanBluetooth) => {
                            if !bt_busy.swap(true, Ordering::SeqCst) {
                                let tx = update_tx.clone();
                                let flag = bt_busy.clone();
                                let _ = thread::Builder::new().name("pane-bt-scan".into()).spawn(move || {
                                    unsafe {
                                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                                    }
                                    let devs = list_paired();
                                    let _ = tx.send(BackgroundUpdate::BtDevices(devs));
                                    flag.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        Ok(WorkerCommand::SetBtConnection { address, connect }) => {
                            if !bt_busy.swap(true, Ordering::SeqCst) {
                                let tx = update_tx.clone();
                                let flag = bt_busy.clone();
                                let _ = thread::Builder::new().name("pane-bt-conn".into()).spawn(move || {
                                    unsafe {
                                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                                    }
                                    let _ = set_device_connection(address, connect);
                                    thread::sleep(Duration::from_millis(500));
                                    let devs = list_paired();
                                    let _ = tx.send(BackgroundUpdate::BtDevices(devs));
                                    flag.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        Ok(WorkerCommand::ListAudioDevices) => {
                            let _ = update_tx.send(BackgroundUpdate::AudioDevices(list_output_devices()));
                        }
                        Ok(WorkerCommand::SetAudioOutput(id)) => {
                            if set_default_output(&id) {
                                audio.refresh_endpoint();
                            }
                            let _ = update_tx.send(BackgroundUpdate::AudioDevices(list_output_devices()));
                            let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                        }
                        Ok(WorkerCommand::UpdatePinned { pinned, unpinned }) => {
                            pinned_apps = pinned;
                            unpinned_apps = unpinned;
                            last_apps = Instant::now();
                            let _ = update_tx.send(BackgroundUpdate::Apps(collect_dock_apps(
                                own_hwnd,
                                &pinned_apps,
                                &unpinned_apps,
                            )));
                        }
                        Ok(WorkerCommand::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                            screen_time.save();
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }

                    let now = Instant::now();
                    if now.duration_since(last_apps) >= Duration::from_millis(1200) {
                        last_apps = now;
                        let _ = update_tx.send(BackgroundUpdate::Apps(collect_dock_apps(
                            own_hwnd,
                            &pinned_apps,
                            &unpinned_apps,
                        )));
                        let _ = update_tx.send(BackgroundUpdate::Media(audio.poll_snapshot()));
                    }
                    if now.duration_since(last_sys) >= Duration::from_secs(2) {
                        last_sys = now;
                        let _ = update_tx.send(BackgroundUpdate::System(telemetry.poll()));
                    }
                    if now.duration_since(last_st) >= Duration::from_secs(3) {
                        let secs = now.duration_since(last_st).as_secs().max(1);
                        last_st = now;
                        let _ = update_tx
                            .send(BackgroundUpdate::ScreenTime(screen_time.record_interval(secs)));
                    }
                    if now.duration_since(last_weather) >= Duration::from_secs(600) {
                        last_weather = now;
                        if let Some(fc) = fetch_open_meteo(cur_lat, cur_lon) {
                            let _ = update_tx.send(BackgroundUpdate::Weather(fc));
                        }
                    }
                }
            });

        Self { cmd_tx, update_rx }
    }
}

fn wmo_code_to_label(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly Clear",
        2 => "Partly Cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        95..=99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

fn fetch_open_meteo(lat: f64, lon: f64) -> Option<WeatherForecast> {
    let path = format!(
        "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,relative_humidity_2m,weather_code&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min,weather_code&timezone=auto&forecast_days=7"
    );
    let body = https_get("api.open-meteo.com", &path, &[])?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;

    let temp_c = v["current"]["temperature_2m"].as_f64()? as f32;
    let humidity_percent = v["current"]["relative_humidity_2m"]
        .as_f64()
        .map(|h| h.clamp(0.0, 100.0).round() as u8)
        .unwrap_or(65);
    let cur_code = v["current"]["weather_code"].as_i64().unwrap_or(0);

    let cur_hour = Local::now().hour() as usize;
    let mut hourly = Vec::new();
    if let (Some(h_temps), Some(h_codes)) = (
        v["hourly"]["temperature_2m"].as_array(),
        v["hourly"]["weather_code"].as_array(),
    ) {
        for offset in 0..6 {
            let idx = cur_hour + offset;
            if let Some(t) = h_temps.get(idx).and_then(|x| x.as_f64()) {
                let c = h_codes.get(idx).and_then(|x| x.as_i64()).unwrap_or(cur_code);
                let hr = (cur_hour + offset) % 24;
                let lbl = if offset == 0 {
                    "Now".to_string()
                } else {
                    format!("{:02}:00", hr)
                };
                hourly.push(HourlyWeather {
                    hour_label: lbl,
                    temp_c: t as f32,
                    condition: wmo_code_to_label(c).to_string(),
                });
            }
        }
    }

    let mut daily = Vec::new();
    if let (Some(d_dates), Some(d_max), Some(d_min), Some(d_codes)) = (
        v["daily"]["time"].as_array(),
        v["daily"]["temperature_2m_max"].as_array(),
        v["daily"]["temperature_2m_min"].as_array(),
        v["daily"]["weather_code"].as_array(),
    ) {
        for i in 0..7.min(d_dates.len()) {
            let date_s = d_dates[i].as_str().unwrap_or("");
            let day_label = if i == 0 {
                "Today".to_string()
            } else if let Ok(nd) = NaiveDate::parse_from_str(date_s, "%Y-%m-%d") {
                nd.format("%a").to_string()
            } else {
                format!("Day {}", i + 1)
            };
            let max_c = d_max.get(i).and_then(|x| x.as_f64()).unwrap_or(temp_c as f64) as f32;
            let min_c = d_min.get(i).and_then(|x| x.as_f64()).unwrap_or(temp_c as f64) as f32;
            let code = d_codes.get(i).and_then(|x| x.as_i64()).unwrap_or(cur_code);
            daily.push(DailyWeather {
                day_label,
                min_c,
                max_c,
                condition: wmo_code_to_label(code).to_string(),
            });
        }
    }

    let (high_c, low_c) = daily
        .first()
        .map(|d| (d.max_c, d.min_c))
        .unwrap_or((temp_c + 3.0, temp_c - 3.0));

    Some(WeatherForecast {
        temp_c,
        high_c,
        low_c,
        humidity_percent,
        condition: wmo_code_to_label(cur_code).to_string(),
        hourly,
        daily,
        loaded: true,
    })
}
