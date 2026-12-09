use pane_core::ColorRgba;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::to_wide_null;

/// Reads the current Windows desktop wallpaper path via `SPI_GETDESKWALLPAPER`,
/// downsamples it with WIC to 48×48 (~9 KB), and returns a soft vibrant accent color
/// for Chameleon Glass borders and Pani's ambient aura.
pub fn read_wallpaper_accent() -> Option<ColorRgba> {
    let path = current_wallpaper_path()?;
    if path.is_empty() || !std::path::Path::new(&path).exists() {
        return None;
    }
    let wide = to_wide_null(&path);

    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;

        let scaler = factory.CreateBitmapScaler().ok()?;
        let tw = 48u32;
        let th = 48u32;
        scaler
            .Initialize(&frame, tw, th, WICBitmapInterpolationModeFant)
            .ok()?;

        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;

        let stride = tw * 4;
        let mut buf = vec![0u8; (stride * th) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut buf).ok()?;

        // Weighted average favoring saturated, mid-to-bright pixels so dark wallpapers
        // still yield a pleasant soft accent instead of muddy black.
        let mut sr = 0.0f64;
        let mut sg = 0.0f64;
        let mut sb = 0.0f64;
        let mut sw = 0.0f64;

        for px in buf.chunks_exact(4) {
            let b = px[0] as f64 / 255.0;
            let g = px[1] as f64 / 255.0;
            let r = px[2] as f64 / 255.0;
            let mx = r.max(g).max(b);
            let mn = r.min(g).min(b);
            let sat = mx - mn;
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let w = 0.08 + sat * 3.0 * (0.25 + lum);
            sr += r * w;
            sg += g * w;
            sb += b * w;
            sw += w;
        }
        if sw <= 0.001 {
            return None;
        }
        let mut r = (sr / sw) as f32;
        let mut g = (sg / sw) as f32;
        let mut b = (sb / sw) as f32;

        // Gently lift too-dark accents so the glass border tint stays luminous
        let mx = r.max(g).max(b);
        if mx < 0.45 && mx > 0.02 {
            let lift = 0.62 / mx;
            r = (r * lift).min(1.0);
            g = (g * lift).min(1.0);
            b = (b * lift).min(1.0);
        }
        // Blend 20% toward soft cyan-white so Chameleon Glass always feels cohesive
        r = (r * 0.80 + 0.14).clamp(0.18, 0.96);
        g = (g * 0.80 + 0.18).clamp(0.22, 0.96);
        b = (b * 0.80 + 0.22).clamp(0.28, 1.0);

        Some(ColorRgba::new(r, g, b, 1.0))
    }
}

fn current_wallpaper_path() -> Option<String> {
    let mut buf = [0u16; 520];
    unsafe {
        if SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..len]))
        } else {
            None
        }
    }
}
