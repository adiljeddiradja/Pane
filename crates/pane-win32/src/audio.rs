use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;

use pane_core::{AudioDevice, IconRgba, MediaSnapshot};
use windows::core::{GUID, HRESULT, PCWSTR};
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

use crate::to_wide_null;

type CoverCache = Option<(String, String, Option<[f32; 3]>, Option<Arc<IconRgba>>)>;

pub struct AudioController {
    endpoint: Option<IAudioEndpointVolume>,
    /// Cover tint + thumbnail are decoded once per track, never on every poll
    cover_cache: RefCell<CoverCache>,
}

fn acquire_endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .ok()
            .and_then(|en| en.GetDefaultAudioEndpoint(eRender, eMultimedia).ok())
            .and_then(|dev| dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok())
    }
}

impl AudioController {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self {
            endpoint: acquire_endpoint(),
            cover_cache: RefCell::new(None),
        }
    }

    /// Re-binds the volume endpoint after the default output device changed.
    pub fn refresh_endpoint(&mut self) {
        self.endpoint = acquire_endpoint();
    }

    pub fn poll_snapshot(&self) -> MediaSnapshot {
        let mut snap = MediaSnapshot {
            device_name: "Speakers".to_string(),
            ..Default::default()
        };

        if let Some(ep) = &self.endpoint {
            unsafe {
                if let Ok(scalar) = ep.GetMasterVolumeLevelScalar() {
                    snap.volume_percent = (scalar.clamp(0.0, 1.0) * 100.0).round() as u8;
                }
                if let Ok(muted) = ep.GetMute() {
                    snap.muted = muted.as_bool();
                }
            }
        }
        if let Some(name) = default_output_name() {
            snap.device_name = name;
        }

        if let Some(session) = current_session() {
            if let Ok(info) = session.GetPlaybackInfo() {
                if let Ok(status) = info.PlaybackStatus() {
                    snap.playing = status
                        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                }
            }
            if let Ok(tl) = session.GetTimelineProperties() {
                if let (Ok(pos), Ok(end)) = (tl.Position(), tl.EndTime()) {
                    snap.position_secs = pos.Duration as f32 / 1.0e7;
                    snap.duration_secs = end.Duration as f32 / 1.0e7;
                }
            }
            if let Some(props) = session
                .TryGetMediaPropertiesAsync()
                .ok()
                .and_then(|op| op.get().ok())
            {
                if let Ok(t) = props.Title() {
                    snap.title = t.to_string();
                }
                if let Ok(a) = props.Artist() {
                    snap.artist = a.to_string();
                }
                let (tint, cover) = self.cover_for(&snap.title, &snap.artist, &props);
                snap.tint = tint;
                snap.cover = cover;
            }
        }
        snap
    }

    fn cover_for(
        &self,
        title: &str,
        artist: &str,
        props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
    ) -> (Option<[f32; 3]>, Option<Arc<IconRgba>>) {
        if let Some((t, a, tint, cover)) = self.cover_cache.borrow().as_ref() {
            if t == title && a == artist {
                return (*tint, cover.clone());
            }
        }
        let (tint, cover) = fetch_cover(props);
        *self.cover_cache.borrow_mut() =
            Some((title.to_string(), artist.to_string(), tint, cover.clone()));
        (tint, cover)
    }

    pub fn set_volume(&self, scalar: f32) {
        if let Some(ep) = &self.endpoint {
            unsafe {
                let _ = ep.SetMasterVolumeLevelScalar(scalar.clamp(0.0, 1.0), std::ptr::null());
            }
        }
    }

    pub fn toggle_mute(&self) {
        if let Some(ep) = &self.endpoint {
            unsafe {
                if let Ok(muted) = ep.GetMute() {
                    let _ = ep.SetMute(!muted.as_bool(), std::ptr::null());
                }
            }
        }
    }

    pub fn toggle_play_pause(&self) {
        if let Some(s) = current_session() {
            let _ = s.TryTogglePlayPauseAsync();
        }
    }

    pub fn skip_next(&self) {
        if let Some(s) = current_session() {
            let _ = s.TrySkipNextAsync();
        }
    }

    pub fn skip_prev(&self) {
        if let Some(s) = current_session() {
            let _ = s.TrySkipPreviousAsync();
        }
    }
}

fn current_session() -> Option<GlobalSystemMediaTransportControlsSession> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()
        .and_then(|op| op.get().ok())
        .and_then(|mgr| mgr.GetCurrentSession().ok())
}

/// Decodes the SMTC thumbnail: returns the saturation-weighted dominant colour (0..1 RGB, slightly
/// darkened for text contrast) and a 48x48 nearest-neighbour thumbnail of the cover.
fn fetch_cover(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> (Option<[f32; 3]>, Option<Arc<IconRgba>>) {
    let decoded = (|| {
        let thumb = props.Thumbnail().ok()?;
        let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
        let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
        let w = decoder.PixelWidth().ok()? as usize;
        let h = decoder.PixelHeight().ok()? as usize;
        let provider = decoder.GetPixelDataAsync().ok()?.get().ok()?;
        let data = provider.DetachPixelData().ok()?;
        let bytes: Vec<u8> = data.to_vec();
        if w == 0 || h == 0 || bytes.len() < w * h * 4 {
            return None;
        }
        Some((w, h, bytes))
    })();
    let Some((w, h, bytes)) = decoded else {
        return (None, None);
    };

    // Dominant colour
    let total = w * h;
    let step = (total / 2500).max(1);
    let (mut sr, mut sg, mut sb, mut sw) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut i = 0usize;
    while i < total {
        let o = i * 4;
        let (b, g, r) = (bytes[o] as f64, bytes[o + 1] as f64, bytes[o + 2] as f64);
        let weight = 0.08 + (r.max(g).max(b) - r.min(g).min(b)) / 255.0;
        sr += r * weight;
        sg += g * weight;
        sb += b * weight;
        sw += weight;
        i += step;
    }
    let tint = if sw > 0.0 {
        let k = 0.82 / 255.0;
        Some([(sr / sw * k) as f32, (sg / sw * k) as f32, (sb / sw * k) as f32])
    } else {
        None
    };

    // 48x48 thumbnail
    const T: usize = 48;
    let mut px = vec![0u8; T * T * 4];
    for y in 0..T {
        let sy = y * h / T;
        for x in 0..T {
            let sx = x * w / T;
            let s = (sy * w + sx) * 4;
            let d = (y * T + x) * 4;
            px[d..d + 4].copy_from_slice(&bytes[s..s + 4]);
        }
    }
    (
        tint,
        Some(Arc::new(IconRgba {
            width: T as u32,
            height: T as u32,
            bgra_premul: px,
        })),
    )
}

// ---------------------------------------------------------------------------- output devices

fn default_output_name() -> Option<String> {
    list_output_devices()
        .into_iter()
        .find(|d| d.is_default)
        .map(|d| d.name)
}

/// Active render endpoints (Speakers, Headphones, Bluetooth audio...) with the current default.
pub fn list_output_devices() -> Vec<AudioDevice> {
    let mut out = Vec::new();
    unsafe {
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let default_id = en
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()
            .and_then(|d| d.GetId().ok())
            .map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const c_void));
                s
            });
        let Ok(coll) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let count = coll.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(dev) = coll.Item(i) else { continue };
            let Ok(id_p) = dev.GetId() else { continue };
            let id = id_p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(id_p.0 as *const c_void));

            let name = dev
                .OpenPropertyStore(STGM_READ)
                .ok()
                .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName).ok())
                .map(|pv| pv.to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Audio device".to_string());

            out.push(AudioDevice {
                is_default: default_id.as_deref() == Some(id.as_str()),
                id,
                name,
            });
        }
    }
    out
}

/// Undocumented-but-stable COM interface used by every audio switcher (SoundSwitch, nircmd...).
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn GetMixFormat(&self, device: PCWSTR, format: *mut *mut c_void) -> HRESULT;
    fn GetDeviceFormat(&self, device: PCWSTR, default: i32, format: *mut *mut c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, device: PCWSTR, a: *mut c_void, b: *mut c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, device: PCWSTR, default: i32, a: *mut i64, b: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, device: PCWSTR, a: *mut i64) -> HRESULT;
    fn GetShareMode(&self, device: PCWSTR, a: *mut c_void) -> HRESULT;
    fn SetShareMode(&self, device: PCWSTR, a: *mut c_void) -> HRESULT;
    fn GetPropertyValue(&self, device: PCWSTR, fx: i32, key: *const c_void, pv: *mut c_void) -> HRESULT;
    fn SetPropertyValue(&self, device: PCWSTR, fx: i32, key: *const c_void, pv: *mut c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, device: PCWSTR, role: i32) -> HRESULT;
    fn SetEndpointVisibility(&self, device: PCWSTR, visible: i32) -> HRESULT;
}

/// Makes `id` the default output for console, multimedia and communications roles.
pub fn set_default_output(id: &str) -> bool {
    unsafe {
        let clsid = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
        let Ok(cfg) = CoCreateInstance::<_, IPolicyConfig>(&clsid, None, CLSCTX_ALL) else {
            return false;
        };
        let wide = to_wide_null(id);
        let mut ok = false;
        for role in [eConsole, eMultimedia, eCommunications] {
            if cfg.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role.0).is_ok() {
                ok = true;
            }
        }
        ok
    }
}
