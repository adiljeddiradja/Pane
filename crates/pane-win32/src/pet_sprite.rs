use pane_core::{IconRgba, PetSprite};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICBitmapSource, IWICImagingFactory,
    IWICPalette, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// Output sprite edge in pixels (128x128 premultiplied BGRA = 64 KB).
const SPRITE_PX: usize = 128;
/// Cap intermediate decode size to 256px via WIC scaler so high-res PNGs never allocate megabytes of RAM.
const MAX_DECODE_PX: u32 = 256;

/// Eye anchors as fractions of the ORIGINAL mascot image (used to place the cyan eye glow).
const EYE_L: (f32, f32) = (0.481, 0.426);
const EYE_R: (f32, f32) = (0.598, 0.426);

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn decode_bgra(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(png).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut orig_w, mut orig_h) = (0u32, 0u32);
        frame.GetSize(&mut orig_w, &mut orig_h).ok()?;
        if orig_w == 0 || orig_h == 0 || orig_w > 8192 || orig_h > 8192 {
            return None;
        }

        // Downscale via WIC before copying to CPU memory so we never allocate a multi-MB raw buffer
        let src: IWICBitmapSource = if orig_w > MAX_DECODE_PX || orig_h > MAX_DECODE_PX {
            let scale = MAX_DECODE_PX as f32 / orig_w.max(orig_h) as f32;
            let tw = ((orig_w as f32 * scale).round() as u32).max(1);
            let th = ((orig_h as f32 * scale).round() as u32).max(1);
            let scaler = factory.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&frame, tw, th, WICBitmapInterpolationModeFant)
                .ok()?;
            scaler.into()
        } else {
            frame.into()
        };

        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(
            &src,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None::<&IWICPalette>,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let mut buf = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut buf).ok()?;
        Some((w, h, buf))
    }
}

/// Decodes the embedded Pani PNG, performs automatic colour-key alpha matting when the image still has a
/// solid dark background (soft anti-aliased edge → cyan glass aura blends with any wallpaper), crops to the
/// mascot and downsamples to a small premultiplied BGRA sprite.
pub fn load_pet_sprite(png: &[u8]) -> Option<PetSprite> {
    let (w, h, mut px) = decode_bgra(png)?;
    let (wu, hu) = (w as usize, h as usize);

    // --- Detect background from the four corner patches ---
    let patch = (wu.min(hu) / 40).max(4);
    let mut sum = [0f32; 4];
    let mut n = 0f32;
    for (cx, cy) in [(0, 0), (wu - patch, 0), (0, hu - patch), (wu - patch, hu - patch)] {
        for y in cy..cy + patch {
            for x in cx..cx + patch {
                let i = (y * wu + x) * 4;
                sum[0] += px[i] as f32;
                sum[1] += px[i + 1] as f32;
                sum[2] += px[i + 2] as f32;
                sum[3] += px[i + 3] as f32;
                n += 1.0;
            }
        }
    }
    let bg = [sum[0] / n, sum[1] / n, sum[2] / n];
    let corner_alpha = sum[3] / n;
    let needs_matte = corner_alpha > 200.0 && (bg[0] + bg[1] + bg[2]) / 3.0 < 90.0;

    // --- Matte (BGRA straight → premultiplied) ---
    for i in (0..px.len()).step_by(4) {
        let (b, g, r, a0) = (px[i] as f32, px[i + 1] as f32, px[i + 2] as f32, px[i + 3] as f32);
        if needs_matte {
            let dist = ((b - bg[0]).abs())
                .max((g - bg[1]).abs())
                .max((r - bg[2]).abs())
                / 255.0;
            let a = smoothstep(0.05, 0.22, dist);
            let k = 1.0 - a;
            let amax = a * 255.0;
            px[i] = (b - bg[0] * k).clamp(0.0, amax) as u8;
            px[i + 1] = (g - bg[1] * k).clamp(0.0, amax) as u8;
            px[i + 2] = (r - bg[2] * k).clamp(0.0, amax) as u8;
            px[i + 3] = amax as u8;
        } else {
            let a = a0 / 255.0;
            px[i] = (b * a) as u8;
            px[i + 1] = (g * a) as u8;
            px[i + 2] = (r * a) as u8;
        }
    }

    // --- Content bounding box (alpha > 25%) ---
    let (mut x0, mut y0, mut x1, mut y1) = (wu, hu, 0usize, 0usize);
    for y in 0..hu {
        for x in 0..wu {
            if px[(y * wu + x) * 4 + 3] > 64 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        x0 = 0;
        y0 = 0;
        x1 = wu - 1;
        y1 = hu - 1;
    }
    let cw = (x1 - x0 + 1) as f32;
    let ch = (y1 - y0 + 1) as f32;
    let side = cw.max(ch) * 1.10;
    let cx = (x0 + x1) as f32 * 0.5;
    let cy = (y0 + y1) as f32 * 0.5;
    let sx0 = (cx - side * 0.5).round() as i64;
    let sy0 = (cy - side * 0.5).round() as i64;
    let side_i = side.round().max(8.0) as i64;

    // --- Area-average downsample of the square crop into SPRITE_PX² premultiplied BGRA ---
    let mut out = vec![0u8; SPRITE_PX * SPRITE_PX * 4];
    let step = side_i as f32 / SPRITE_PX as f32;
    for oy in 0..SPRITE_PX {
        for ox in 0..SPRITE_PX {
            let fx0 = sx0 as f32 + ox as f32 * step;
            let fy0 = sy0 as f32 + oy as f32 * step;
            let ix0 = fx0.floor() as i64;
            let iy0 = fy0.floor() as i64;
            let ix1 = ((fx0 + step).ceil() as i64).max(ix0 + 1);
            let iy1 = ((fy0 + step).ceil() as i64).max(iy0 + 1);
            let mut acc = [0u32; 4];
            let mut cnt = 0u32;
            for yy in iy0..iy1 {
                for xx in ix0..ix1 {
                    cnt += 1;
                    if xx < 0 || yy < 0 || xx >= wu as i64 || yy >= hu as i64 {
                        continue;
                    }
                    let i = (yy as usize * wu + xx as usize) * 4;
                    acc[0] += px[i] as u32;
                    acc[1] += px[i + 1] as u32;
                    acc[2] += px[i + 2] as u32;
                    acc[3] += px[i + 3] as u32;
                }
            }
            let o = (oy * SPRITE_PX + ox) * 4;
            if cnt > 0 {
                out[o] = (acc[0] / cnt) as u8;
                out[o + 1] = (acc[1] / cnt) as u8;
                out[o + 2] = (acc[2] / cnt) as u8;
                out[o + 3] = (acc[3] / cnt) as u8;
            }
        }
    }

    let map = |fx: f32, fy: f32| -> (f32, f32) {
        (
            ((fx * wu as f32 - sx0 as f32) / side_i as f32).clamp(0.0, 1.0),
            ((fy * hu as f32 - sy0 as f32) / side_i as f32).clamp(0.0, 1.0),
        )
    };

    Some(PetSprite {
        icon: IconRgba {
            width: SPRITE_PX as u32,
            height: SPRITE_PX as u32,
            bgra_premul: out,
        },
        eye_l: map(EYE_L.0, EYE_L.1),
        eye_r: map(EYE_R.0, EYE_R.1),
    })
}
