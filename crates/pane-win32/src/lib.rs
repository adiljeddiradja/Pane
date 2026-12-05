pub mod appbar;
pub mod apps;
pub mod audio;
pub mod backdrop_capture;
pub mod bluetooth;
pub mod dpapi;
pub mod dwm;
pub mod fullscreen;
pub mod hotkey;
pub mod http;
pub mod icon;
pub mod monitor;
pub mod pet_sound;
pub mod pet_sprite;
pub mod screen_time;
pub mod startmenu;
pub mod startup;
pub mod system_info;
pub mod taskbar;
pub mod tray;
pub mod wifi;

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
