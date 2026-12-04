use windows::core::{Interface, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
};
use windows::Win32::Graphics::Direct3D11::{ID3D11RenderTargetView, ID3D11Texture2D};
use windows::Win32::Graphics::DirectComposition::{IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use crate::device::GpuDevice;

pub struct DCompSurface {
    pub swap_chain: IDXGISwapChain1,
    pub dcomp_target: IDCompositionTarget,
    pub dcomp_visual: IDCompositionVisual,
    pub d2d_ctx: ID2D1DeviceContext,
    pub d2d_bitmap: Option<ID2D1Bitmap1>,
    pub d3d_rtv: Option<ID3D11RenderTargetView>,
    pub width: u32,
    pub height: u32,
}

impl DCompSurface {
    pub fn new(gpu: &GpuDevice, hwnd: HWND, width: u32, height: u32, dpi: f32) -> Result<Self> {
        let width = width.max(2);
        let height = height.max(2);
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swap_chain = gpu
                .dxgi_factory
                .CreateSwapChainForComposition(&gpu.d3d_device, &desc, None)?;
            let dcomp_target = gpu.dcomp_device.CreateTargetForHwnd(hwnd, true)?;
            let dcomp_visual = gpu.dcomp_device.CreateVisual()?;
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            gpu.dcomp_device.Commit()?;

            let d2d_ctx = gpu
                .d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d_ctx.SetDpi(dpi, dpi);

            let mut surface = Self {
                swap_chain,
                dcomp_target,
                dcomp_visual,
                d2d_ctx,
                d2d_bitmap: None,
                d3d_rtv: None,
                width,
                height,
            };
            surface.bind_backbuffer(gpu, dpi)?;
            Ok(surface)
        }
    }

    pub fn resize(&mut self, gpu: &GpuDevice, width: u32, height: u32, dpi: f32) -> Result<()> {
        let width = width.max(2);
        let height = height.max(2);
        if self.width == width && self.height == height {
            unsafe {
                self.d2d_ctx.SetDpi(dpi, dpi);
            }
            return Ok(());
        }
        unsafe {
            self.d2d_ctx.SetTarget(None);
            self.d2d_bitmap = None;
            self.d3d_rtv = None;
            self.swap_chain
                .ResizeBuffers(2, width, height, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))?;
            self.width = width;
            self.height = height;
            self.d2d_ctx.SetDpi(dpi, dpi);
        }
        self.bind_backbuffer(gpu, dpi)?;
        Ok(())
    }

    fn bind_backbuffer(&mut self, gpu: &GpuDevice, dpi: f32) -> Result<()> {
        unsafe {
            let backbuffer_tex: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            let mut rtv = None;
            gpu.d3d_device
                .CreateRenderTargetView(&backbuffer_tex, None, Some(&mut rtv))?;
            self.d3d_rtv = rtv;

            let dxgi_surface: IDXGISurface = backbuffer_tex.cast()?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bmp = self
                .d2d_ctx
                .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))?;
            self.d2d_ctx.SetTarget(&bmp);
            self.d2d_bitmap = Some(bmp);
            Ok(())
        }
    }

    pub fn present(&self, gpu: &GpuDevice) {
        unsafe {
            let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            let _ = gpu.dcomp_device.Commit();
        }
    }
}
