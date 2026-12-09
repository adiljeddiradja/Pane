use windows::core::Interface;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_ACCESS_LOST,
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
};

/// Captures only the rectangular region of the desktop behind the dock via DXGI Desktop Duplication.
/// Checks `GetFrameDirtyRects` so when nothing behind the dock changed, zero GPU copies or redraws occur.
pub struct BackdropCapture {
    duplication: Option<IDXGIOutputDuplication>,
    region_tex: Option<ID3D11Texture2D>,
    tex_w: u32,
    tex_h: u32,
    has_valid_frame: bool,
}

impl BackdropCapture {
    /// Creates a lazy backdrop capture handle that allocates ZERO GPU/DWM duplication buffers
    /// until `capture_if_dirty` is actually invoked (only for backdrop-shader themes).
    pub fn new(_device: &ID3D11Device) -> Self {
        Self {
            duplication: None,
            region_tex: None,
            tex_w: 0,
            tex_h: 0,
            has_valid_frame: false,
        }
    }

    /// Releases DXGI Desktop Duplication & region texture to free RAM/VRAM when not using Liquid Glass.
    pub fn release(&mut self) {
        self.duplication = None;
        self.region_tex = None;
        self.tex_w = 0;
        self.tex_h = 0;
        self.has_valid_frame = false;
    }

    pub fn init_duplication(&mut self, device: &ID3D11Device) {
        self.duplication = None;
        unsafe {
            let Ok(dxgi_dev) = device.cast::<IDXGIDevice>() else {
                return;
            };
            let Ok(adapter) = dxgi_dev.GetAdapter() else {
                return;
            };
            let Ok(output) = adapter.EnumOutputs(0) else {
                return;
            };
            let Ok(output1) = output.cast::<IDXGIOutput1>() else {
                return;
            };
            if let Ok(dupl) = output1.DuplicateOutput(device) {
                self.duplication = Some(dupl);
            }
        }
    }

    fn ensure_region_texture(&mut self, device: &ID3D11Device, w: u32, h: u32) -> bool {
        if w == 0 || h == 0 {
            return false;
        }
        if self.region_tex.is_some() && self.tex_w == w && self.tex_h == h {
            return true;
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut tex = None;
        unsafe {
            if device.CreateTexture2D(&desc, None, Some(&mut tex)).is_ok() {
                self.region_tex = tex;
                self.tex_w = w;
                self.tex_h = h;
                self.has_valid_frame = false;
                return true;
            }
        }
        false
    }

    /// Returns `true` if the region behind `dock_rect` actually changed and was copied into `region_texture()`.
    /// Returns `false` immediately on timeout or when dirty rects do not intersect the dock (0% GPU/CPU work).
    pub fn capture_if_dirty(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        dock_rect: RECT,
        force: bool,
    ) -> bool {
        let w = (dock_rect.right - dock_rect.left).max(1) as u32;
        let h = (dock_rect.bottom - dock_rect.top).max(1) as u32;
        if !self.ensure_region_texture(device, w, h) {
            return false;
        }
        if self.duplication.is_none() {
            self.init_duplication(device);
        }
        let Some(dupl) = self.duplication.clone() else {
            return false;
        };

        unsafe {
            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut desktop_res: Option<IDXGIResource> = None;
            let timeout_ms = if force || !self.has_valid_frame { 16 } else { 0 };
            let res = dupl.AcquireNextFrame(timeout_ms, &mut frame_info, &mut desktop_res);
            match res {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return false,
                Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                    self.init_duplication(device);
                    return false;
                }
                Err(_) => return false,
                Ok(()) => {}
            }

            let mut intersects = force || frame_info.TotalMetadataBufferSize == 0;
            if !intersects && frame_info.TotalMetadataBufferSize > 0 {
                let cap = (frame_info.TotalMetadataBufferSize as usize)
                    / std::mem::size_of::<RECT>().max(1);
                let mut rects = vec![RECT::default(); cap.max(1)];
                let mut required = 0u32;
                if dupl
                    .GetFrameDirtyRects(
                        (rects.len() * std::mem::size_of::<RECT>()) as u32,
                        rects.as_mut_ptr(),
                        &mut required,
                    )
                    .is_ok()
                {
                    let count = (required as usize) / std::mem::size_of::<RECT>();
                    for r in &rects[..count.min(rects.len())] {
                        if rects_intersect(*r, dock_rect) {
                            intersects = true;
                            break;
                        }
                    }
                } else {
                    intersects = true;
                }
            }

            let mut copied = false;
            if intersects {
                if let (Some(res), Some(dst)) = (desktop_res, &self.region_tex) {
                    if let Ok(src_tex) = res.cast::<ID3D11Texture2D>() {
                        let mut src_desc = D3D11_TEXTURE2D_DESC::default();
                        src_tex.GetDesc(&mut src_desc);
                        let left = (dock_rect.left.max(0) as u32).min(src_desc.Width.saturating_sub(1));
                        let top = (dock_rect.top.max(0) as u32).min(src_desc.Height.saturating_sub(1));
                        let right = (left + w).min(src_desc.Width);
                        let bottom = (top + h).min(src_desc.Height);
                        if right > left && bottom > top {
                            let src_box = D3D11_BOX {
                                left,
                                top,
                                front: 0,
                                right,
                                bottom,
                                back: 1,
                            };
                            ctx.CopySubresourceRegion(dst, 0, 0, 0, 0, &src_tex, 0, Some(&src_box));
                            self.has_valid_frame = true;
                            copied = true;
                        }
                    }
                }
            }

            let _ = dupl.ReleaseFrame();
            copied
        }
    }

    pub fn region_texture(&self) -> Option<&ID3D11Texture2D> {
        if self.has_valid_frame {
            self.region_tex.as_ref()
        } else {
            None
        }
    }
}

fn rects_intersect(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}
