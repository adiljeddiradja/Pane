use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN, VK_SPACE,
};

pub const HOTKEY_ID_TOGGLE_DOCK: i32 = 1;
pub const HOTKEY_ID_OPEN_PICKER: i32 = 2;
pub const HOTKEY_ID_CLIPBOARD: i32 = 3;

pub struct HotkeyManager {
    hwnd: HWND,
    registered_ids: Vec<i32>,
}

impl HotkeyManager {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            registered_ids: Vec::new(),
        }
    }

    pub fn register_shortcut(&mut self, id: i32, spec: &str) -> bool {
        let Some((mods, vk)) = parse_hotkey_spec(spec) else {
            return false;
        };
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, id);
            if RegisterHotKey(self.hwnd, id, mods | MOD_NOREPEAT, vk).is_ok() {
                if !self.registered_ids.contains(&id) {
                    self.registered_ids.push(id);
                }
                return true;
            }
        }
        false
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        unsafe {
            for &id in &self.registered_ids {
                let _ = UnregisterHotKey(self.hwnd, id);
            }
        }
    }
}

fn parse_hotkey_spec(spec: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut vk = None;
    for part in spec.split('+').map(|s| s.trim()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" => mods |= MOD_WIN,
            "space" => vk = Some(VK_SPACE.0 as u32),
            s if s.len() == 1 => {
                let b = s.as_bytes()[0].to_ascii_uppercase();
                if b.is_ascii_alphanumeric() {
                    vk = Some(b as u32);
                }
            }
            _ => {}
        }
    }
    vk.map(|k| (mods, k))
}
