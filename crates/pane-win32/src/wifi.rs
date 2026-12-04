use std::os::windows::process::CommandExt;
use std::process::Command;

use pane_core::WifiNetwork;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

/// Lists nearby Wi-Fi networks through `netsh wlan`. Parsing relies on structure rather than
/// translated labels, so it also works on non-English Windows (e.g. Indonesian).
pub fn scan_wifi() -> Vec<WifiNetwork> {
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
    list.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)));
    list
}

fn parse_networks(text: &str) -> Vec<WifiNetwork> {
    let mut list: Vec<WifiNetwork> = Vec::new();
    let mut in_block = false;
    let mut idx_in_block = 0usize;
    for line in text.lines() {
        let t = line.trim();
        // "SSID 1 : Name" (BSSID lines start with "BSSID", so they never match)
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
            // 2nd line of a block is the authentication type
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
            // "All User Profile" / "Profil Semua Pengguna"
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
