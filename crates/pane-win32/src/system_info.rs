use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

use pane_core::SystemSnapshot;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::core::{w, PCWSTR};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{CloseHandle, FILETIME, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::monitor::primary_monitor;
use crate::to_wide_null;

pub struct SystemTelemetry {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    prev_rx: u64,
    prev_tx: u64,
    prev_time: Instant,
    last_disk_check: Instant,
    last_radio_check: Instant,
    snapshot: SystemSnapshot,
}

impl SystemTelemetry {
    pub fn new() -> Self {
        let (idle, kernel, user) = read_cpu_times();
        let (rx, tx) = read_network_bytes();
        let past = Instant::now() - Duration::from_secs(60);
        let mut s = Self {
            prev_idle: idle,
            prev_kernel: kernel,
            prev_user: user,
            prev_rx: rx,
            prev_tx: tx,
            prev_time: Instant::now(),
            last_disk_check: past,
            last_radio_check: past,
            snapshot: SystemSnapshot::default(),
        };
        s.snapshot.brightness_percent = read_monitor_brightness().unwrap_or(70);
        s.poll();
        s
    }

    pub fn poll(&mut self) -> SystemSnapshot {
        let now = Instant::now();
        let dt = (now - self.prev_time).as_secs_f32().max(0.25);
        self.prev_time = now;

        // 1. CPU %
        let (idle, kernel, user) = read_cpu_times();
        let d_idle = idle.saturating_sub(self.prev_idle);
        let d_kernel = kernel.saturating_sub(self.prev_kernel);
        let d_user = user.saturating_sub(self.prev_user);
        let d_total = d_kernel.saturating_add(d_user);
        if d_total > 0 {
            let busy = d_total.saturating_sub(d_idle);
            let pct = ((busy as f64 / d_total as f64) * 100.0).clamp(0.0, 100.0) as u8;
            self.snapshot.cpu_percent = pct;
            push_history(&mut self.snapshot.cpu_history, pct as f32 / 100.0);
        }
        self.prev_idle = idle;
        self.prev_kernel = kernel;
        self.prev_user = user;

        // 2. RAM % + real GB used/total
        unsafe {
            let mut mem = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut mem).is_ok() {
                let pct = mem.dwMemoryLoad.min(100) as u8;
                self.snapshot.ram_percent = pct;
                let gb = 1024.0 * 1024.0 * 1024.0;
                self.snapshot.ram_total_gb = (mem.ullTotalPhys as f64 / gb) as f32;
                self.snapshot.ram_used_gb =
                    ((mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys)) as f64 / gb) as f32;
                push_history(&mut self.snapshot.ram_history, pct as f32 / 100.0);
            }
        }

        // 2b. Real Disk Space on C:\ (throttled to every 30s)
        if now.duration_since(self.last_disk_check) >= Duration::from_secs(30) {
            self.last_disk_check = now;
            unsafe {
                let mut free_avail = 0u64;
                let mut total_bytes = 0u64;
                let mut total_free = 0u64;
                if GetDiskFreeSpaceExW(
                    w!("C:\\"),
                    Some(&mut free_avail),
                    Some(&mut total_bytes),
                    Some(&mut total_free),
                )
                .is_ok()
                    && total_bytes > 0
                {
                    let gb = 1024.0 * 1024.0 * 1024.0;
                    self.snapshot.disk_total_gb = (total_bytes as f64 / gb) as f32;
                    self.snapshot.disk_used_gb =
                        ((total_bytes.saturating_sub(total_free)) as f64 / gb) as f32;
                }
            }
        }

        // 3. Network KB/s
        let (rx, tx) = read_network_bytes();
        let rx_kbps = rx.saturating_sub(self.prev_rx) as f32 / 1024.0 / dt;
        let tx_kbps = tx.saturating_sub(self.prev_tx) as f32 / 1024.0 / dt;
        self.prev_rx = rx;
        self.prev_tx = tx;
        self.snapshot.net_down_kbps = rx_kbps;
        self.snapshot.net_up_kbps = tx_kbps;
        let norm_net = ((rx_kbps + tx_kbps) / 5000.0).clamp(0.02, 1.0);
        push_history(&mut self.snapshot.net_history, norm_net);

        // 4. Battery
        unsafe {
            let mut pwr = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut pwr).is_ok() {
                self.snapshot.battery_percent = if pwr.BatteryLifePercent <= 100 {
                    pwr.BatteryLifePercent
                } else {
                    100
                };
                self.snapshot.battery_charging = pwr.ACLineStatus == 1;
            }
        }

        // 5. Thermal estimate scaled smoothly from CPU load (without requiring admin ring0 driver)
        self.snapshot.cpu_temp_c = 42.0 + (self.snapshot.cpu_percent as f32) * 0.42;

        // 6. Real Wi-Fi / Bluetooth radio state (throttled to every 10s to avoid WinRT RPC overhead)
        if now.duration_since(self.last_radio_check) >= Duration::from_secs(10) {
            self.last_radio_check = now;
            let (wifi, bt) = read_radio_states();
            if let Some(on) = wifi {
                self.snapshot.wifi_enabled = on;
            }
            if let Some(on) = bt {
                self.snapshot.bluetooth_enabled = on;
            }
        }

        self.snapshot.clone()
    }

    pub fn set_brightness(&mut self, percent: u8) {
        let clamped = percent.min(100);
        self.snapshot.brightness_percent = clamped;
        let _ = write_monitor_brightness(clamped);
    }

    pub fn toggle_wifi(&mut self) {
        let next = !self.snapshot.wifi_enabled;
        if set_radio(RadioKind::WiFi, next) {
            self.snapshot.wifi_enabled = next;
        }
    }

    pub fn toggle_bluetooth(&mut self) {
        let next = !self.snapshot.bluetooth_enabled;
        if set_radio(RadioKind::Bluetooth, next) {
            self.snapshot.bluetooth_enabled = next;
        }
    }
}

fn push_history(buf: &mut Vec<f32>, val: f32) {
    if buf.len() >= 16 {
        buf.remove(0);
    }
    buf.push(val);
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_cpu_times() -> (u64, u64, u64) {
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            (
                filetime_to_u64(idle),
                filetime_to_u64(kernel),
                filetime_to_u64(user),
            )
        } else {
            (0, 0, 0)
        }
    }
}

fn read_network_bytes() -> (u64, u64) {
    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr).is_err() || table_ptr.is_null() {
            return (0, 0);
        }
        let table = &*table_ptr;
        let count = table.NumEntries as usize;
        let rows = std::slice::from_raw_parts(table.Table.as_ptr(), count);
        let mut rx = 0u64;
        let mut tx = 0u64;
        for row in rows {
            if row.InterfaceAndOperStatusFlags._bitfield != 0 {
                rx = rx.saturating_add(row.InOctets);
                tx = tx.saturating_add(row.OutOctets);
            }
        }
        FreeMibTable(table_ptr as *const _);
        (rx, tx)
    }
}

#[repr(C)]
struct DisplayBrightness {
    display_policy: u8,
    ac_brightness: u8,
    dc_brightness: u8,
}

const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;
const IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: u32 = 0x0023_049C;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

extern "system" {
    fn DeviceIoControl(
        hdevice: HANDLE,
        dwiocontrolcode: u32,
        lpinbuffer: *const core::ffi::c_void,
        ninbuffersize: u32,
        lpoutbuffer: *mut core::ffi::c_void,
        noutbuffersize: u32,
        lpbytesreturned: *mut u32,
        lpoverlapped: *mut core::ffi::c_void,
    ) -> i32;
}

fn read_lcd_brightness() -> Option<u8> {
    unsafe {
        let h = CreateFileW(
            w!("\\\\.\\LCD"),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            HANDLE::default(),
        )
        .ok()?;
        let mut db = DisplayBrightness {
            display_policy: 0,
            ac_brightness: 0,
            dc_brightness: 0,
        };
        let mut ret = 0u32;
        let ok = DeviceIoControl(
            h,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            std::ptr::null(),
            0,
            &mut db as *mut _ as *mut _,
            std::mem::size_of::<DisplayBrightness>() as u32,
            &mut ret,
            std::ptr::null_mut(),
        ) != 0;
        let _ = CloseHandle(h);
        if ok {
            let val = if db.display_policy == 2 {
                db.dc_brightness
            } else {
                db.ac_brightness
            };
            Some(val.min(100))
        } else {
            None
        }
    }
}

fn write_lcd_brightness(percent: u8) -> bool {
    unsafe {
        let Ok(h) = CreateFileW(
            w!("\\\\.\\LCD"),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            HANDLE::default(),
        ) else {
            return false;
        };
        let db = DisplayBrightness {
            display_policy: 3, // apply to both AC and DC
            ac_brightness: percent.min(100),
            dc_brightness: percent.min(100),
        };
        let mut ret = 0u32;
        let ok = DeviceIoControl(
            h,
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            &db as *const _ as *const _,
            std::mem::size_of::<DisplayBrightness>() as u32,
            std::ptr::null_mut(),
            0,
            &mut ret,
            std::ptr::null_mut(),
        ) != 0;
        let _ = CloseHandle(h);
        ok
    }
}

fn read_wmi_brightness() -> Option<u8> {
    let out = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.trim().parse::<u8>().ok().map(|v| v.min(100))
}

fn write_wmi_brightness(percent: u8) -> bool {
    let pct = percent.min(100);
    let script = format!(
        "(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1).WmiSetBrightness(0, {pct})"
    );
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn read_monitor_brightness() -> Option<u8> {
    // 1. Instant internal laptop LCD driver
    if let Some(v) = read_lcd_brightness() {
        return Some(v);
    }
    // 2. External monitor DDC/CI
    let mon = primary_monitor();
    unsafe {
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(mon.handle, &mut count).is_ok() && count > 0 {
            let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(mon.handle, &mut phys).is_ok() {
                let mut min_b = 0u32;
                let mut cur_b = 0u32;
                let mut max_b = 100u32;
                let ok = GetMonitorBrightness(
                    phys[0].hPhysicalMonitor,
                    &mut min_b,
                    &mut cur_b,
                    &mut max_b,
                ) != 0;
                let _ = DestroyPhysicalMonitors(&phys);
                if ok && max_b > min_b {
                    return Some((((cur_b - min_b) * 100) / (max_b - min_b)).min(100) as u8);
                }
            }
        }
    }
    // 3. Universal Windows 10/11 laptop WMI fallback
    read_wmi_brightness()
}

fn write_monitor_brightness(percent: u8) -> bool {
    // 1. Instant internal laptop LCD driver (<1ms)
    if write_lcd_brightness(percent) {
        return true;
    }
    // 2. External monitor DDC/CI
    let mon = primary_monitor();
    unsafe {
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(mon.handle, &mut count).is_ok() && count > 0 {
            let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(mon.handle, &mut phys).is_ok() {
                let mut min_b = 0u32;
                let mut cur_b = 0u32;
                let mut max_b = 100u32;
                let mut ok = false;
                if GetMonitorBrightness(
                    phys[0].hPhysicalMonitor,
                    &mut min_b,
                    &mut cur_b,
                    &mut max_b,
                ) != 0
                    && max_b >= min_b
                {
                    let target = min_b + ((max_b - min_b) * percent as u32) / 100;
                    ok = SetMonitorBrightness(phys[0].hPhysicalMonitor, target) != 0;
                }
                let _ = DestroyPhysicalMonitors(&phys);
                if ok {
                    return true;
                }
            }
        }
    }
    // 3. Universal Windows 10/11 laptop WMI fallback (works without admin!)
    write_wmi_brightness(percent)
}

pub fn open_ms_settings(uri: &str) {
    unsafe {
        let w_uri = to_wide_null(uri);
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(w_uri.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Registers or removes LumaBar from HKCU\Software\Microsoft\Windows\CurrentVersion\Run (no admin needed).
pub fn set_launch_at_startup(enable: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let val = format!("\"{}\"", exe.display());
                let wide = to_wide_null(&val);
                let bytes =
                    std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                RegSetValueExW(hkey, w!("Pane"), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            let _ = RegDeleteValueW(hkey, w!("Pane"));
            true
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// Reads the real Wi-Fi and Bluetooth radio on/off state.
fn read_radio_states() -> (Option<bool>, Option<bool>) {
    let mut wifi = None;
    let mut bt = None;
    let Some(list) = Radio::GetRadiosAsync().ok().and_then(|op| op.get().ok()) else {
        return (wifi, bt);
    };
    let count = list.Size().unwrap_or(0);
    for i in 0..count {
        let Ok(radio) = list.GetAt(i) else { continue };
        if let (Ok(kind), Ok(state)) = (radio.Kind(), radio.State()) {
            let on = state == RadioState::On;
            if kind == RadioKind::WiFi {
                wifi = Some(on);
            } else if kind == RadioKind::Bluetooth {
                bt = Some(on);
            }
        }
    }
    (wifi, bt)
}

/// Actually switches the Wi-Fi / Bluetooth radio on or off. Returns true on success.
fn set_radio(target: RadioKind, on: bool) -> bool {
    if let Some(access) = Radio::RequestAccessAsync().ok().and_then(|op| op.get().ok()) {
        if access != RadioAccessStatus::Allowed {
            return false;
        }
    }
    let Some(list) = Radio::GetRadiosAsync().ok().and_then(|op| op.get().ok()) else {
        return false;
    };
    let wanted = if on { RadioState::On } else { RadioState::Off };
    let mut changed = false;
    let count = list.Size().unwrap_or(0);
    for i in 0..count {
        let Ok(radio) = list.GetAt(i) else { continue };
        if radio.Kind().ok() == Some(target) {
            if let Some(res) = radio.SetStateAsync(wanted).ok().and_then(|op| op.get().ok()) {
                if res == RadioAccessStatus::Allowed {
                    changed = true;
                }
            }
        }
    }
    changed
}
