use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

use pane_core::WifiNetwork;
use windows::core::GUID;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[repr(C)]
struct WlanInterfaceInfo {
    interface_guid: GUID,
    interface_description: [u16; 256],
    is_state: u32,
}

#[repr(C)]
struct WlanInterfaceInfoList {
    number_of_items: u32,
    index: u32,
    interface_info: [WlanInterfaceInfo; 1],
}

#[link(name = "wlanapi")]
extern "system" {
    fn WlanOpenHandle(
        client_version: u32,
        reserved: *mut c_void,
        negotiated_version: *mut u32,
        client_handle: *mut *mut c_void,
    ) -> u32;
    fn WlanCloseHandle(client_handle: *mut c_void, reserved: *mut c_void) -> u32;
    fn WlanEnumInterfaces(
        client_handle: *mut c_void,
        reserved: *mut c_void,
        interface_list: *mut *mut WlanInterfaceInfoList,
    ) -> u32;
    fn WlanScan(
        client_handle: *mut c_void,
        interface_guid: *const GUID,
        dot11_ssid: *const c_void,
        ie_data: *const c_void,
        reserved: *mut c_void,
    ) -> u32;
    fn WlanFreeMemory(memory: *mut c_void);
}

/// Triggers an active hardware WLAN scan on all Wi-Fi adapters via `wlanapi.dll`
/// so Windows refreshes nearby 2.4/5GHz networks instead of returning stale cache.
pub fn trigger_wlan_scan() -> bool {
    unsafe {
        let mut ver = 0u32;
        let mut handle: *mut c_void = std::ptr::null_mut();
        if WlanOpenHandle(2, std::ptr::null_mut(), &mut ver, &mut handle) != 0 || handle.is_null() {
            return false;
        }
        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        let mut triggered = false;
        if WlanEnumInterfaces(handle, std::ptr::null_mut(), &mut list_ptr) == 0 && !list_ptr.is_null()
        {
            let count = (*list_ptr).number_of_items as usize;
            let base = (*list_ptr).interface_info.as_ptr();
            for i in 0..count {
                let info = &*base.add(i);
                if WlanScan(
                    handle,
                    &info.interface_guid,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    triggered = true;
                }
            }
            WlanFreeMemory(list_ptr as *mut c_void);
        }
        let _ = WlanCloseHandle(handle, std::ptr::null_mut());
        triggered
    }
}

fn netsh(args: &[&str]) -> String {
    match Command::new("netsh")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => String::new(),
    }
}

/// Lists nearby Wi-Fi networks through `netsh wlan`.
/// When `active_scan` is true, triggers a real `WlanScan` first and waits briefly for beacons.
pub fn scan_wifi_ex(active_scan: bool) -> Vec<WifiNetwork> {
    if active_scan && trigger_wlan_scan() {
        std::thread::sleep(Duration::from_millis(1350));
    }
    let networks = netsh(&["wlan", "show", "networks", "mode=bssid"]);
    let interfaces = netsh(&["wlan", "show", "interfaces"]);
    let profiles = netsh(&["wlan", "show", "profiles"]);

    let connected = parse_connected(&interfaces);
    let saved = parse_profiles(&profiles);
    let mut list = parse_networks(&networks);

    list.retain(|n| !n.ssid.is_empty());
    list.dedup_by(|a, b| a.ssid == b.ssid);
    for n in &mut list {
        n.connected = connected.as_deref() == Some(n.ssid.as_str());
        n.saved = saved.iter().any(|p| p == &n.ssid);
    }
    // If connected SSID wasn't in the scan list, still show it at the top
    if let Some(ref conn) = connected {
        if !list.iter().any(|n| &n.ssid == conn) {
            list.push(WifiNetwork {
                ssid: conn.clone(),
                signal: 90,
                secure: true,
                connected: true,
                saved: true,
            });
        }
    }
    list.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)));
    list
}

/// Lists nearby Wi-Fi networks (triggers active hardware scan first).
pub fn scan_wifi() -> Vec<WifiNetwork> {
    scan_wifi_ex(true)
}

fn parse_networks(text: &str) -> Vec<WifiNetwork> {
    let mut list: Vec<WifiNetwork> = Vec::new();
    let mut in_block = false;
    let mut idx_in_block = 0usize;
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("SSID") {
            if let Some((head, val)) = rest.split_once(':') {
                let head = head.trim();
                if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
                    list.push(WifiNetwork {
                        ssid: val.trim().to_string(),
                        signal: 0,
                        secure: true,
                        connected: false,
                        saved: false,
                    });
                    in_block = true;
                    idx_in_block = 0;
                    continue;
                }
            }
        }
        if !in_block {
            continue;
        }
        idx_in_block += 1;
        if let Some((_, val)) = t.split_once(':') {
            let v = val.trim();
            if idx_in_block == 2 {
                let lv = v.to_lowercase();
                if let Some(n) = list.last_mut() {
                    n.secure = !(lv.contains("open") || lv.contains("terbuka") || lv.contains("buka"));
                }
            }
            if let Some(num) = v.strip_suffix('%') {
                if let Ok(s) = num.trim().parse::<u8>() {
                    if let Some(n) = list.last_mut() {
                        n.signal = n.signal.max(s);
                    }
                }
            }
        }
    }
    list
}

fn parse_connected(text: &str) -> Option<String> {
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("SSID") && !t.starts_with("SSID ") || t.starts_with("SSID ") {
            if let Some((head, val)) = t.split_once(':') {
                if head.trim() == "SSID" {
                    let v = val.trim();
                    if !v.is_empty() {
                        return Some(v.to_string());
                    }
                }
            }
        }
    }
    None
}

fn parse_profiles(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some((key, val)) = line.split_once(':') {
            if key.to_lowercase().contains("rofil") && !val.trim().is_empty() {
                out.push(val.trim().to_string());
            }
        }
    }
    out
}

/// Connects to a network that already has a saved Windows profile.
pub fn connect_wifi(ssid: &str) -> bool {
    if ssid.contains('"') || ssid.is_empty() {
        return false;
    }
    Command::new("netsh")
        .raw_arg(format!("wlan connect name=\"{ssid}\" ssid=\"{ssid}\""))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn disconnect_wifi() -> bool {
    Command::new("netsh")
        .args(["wlan", "disconnect"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
