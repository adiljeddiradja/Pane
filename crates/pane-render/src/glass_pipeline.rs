use pane_core::{DockTheme, ThemeTokens};
use windows::core::{s, Result};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Buffer, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BUFFER_DESC, D3D11_COMPARISON_NEVER,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_USAGE_DEFAULT, D3D11_VIEWPORT,
};

use crate::device::GpuDevice;

const COMMON_VS_SRC: &str = include_str!("../../../assets/shaders/common_quad.hlsl");
const LIQUID_GLASS_PS_SRC: &str = include_str!("../../../assets/shaders/liquid_glass.hlsl");
const IOS_GLASS_PS_SRC: &str = include_str!("../../../assets/shaders/ios_glass.hlsl");

#[repr(C)]
#[derive(Clone, Copy)]
struct GlassParamsCBuffer {
    resolution: [f32; 2],
    corner_radius: f32,
    refraction_strength: f32,
    tint_color: [f32; 4],
    rim_color: [f32; 4],
    blur_radius: f32,
    saturation: f32,
    _pad: [f32; 2],
    capsule_rect: [f32; 4],
}

pub struct GlassPipeline {
    vs: ID3D11VertexShader,
    ps_liquid: ID3D11PixelShader,
    ps_ios: ID3D11PixelShader,
    cbuffer: ID3D11Buffer,
    sampler: ID3D11SamplerState,
}

impl GlassPipeline {
    pub fn new(gpu: &GpuDevice) -> Result<Self> {
        unsafe {
            let vs_blob = compile_shader(COMMON_VS_SRC, s!("main_vs"), s!("vs_5_0"))?;
            let ps_liq_blob = compile_shader(LIQUID_GLASS_PS_SRC, s!("main_ps"), s!("ps_5_0"))?;
            let ps_ios_blob = compile_shader(IOS_GLASS_PS_SRC, s!("main_ps"), s!("ps_5_0"))?;

            let mut vs = None;
            gpu.d3d_device.CreateVertexShader(
                std::slice::from_raw_parts(
                    vs_blob.GetBufferPointer() as *const u8,
                    vs_blob.GetBufferSize(),
                ),
                None,
                Some(&mut vs),
            )?;
            let mut ps_liquid = None;
            gpu.d3d_device.CreatePixelShader(
                std::slice::from_raw_parts(
                    ps_liq_blob.GetBufferPointer() as *const u8,
                    ps_liq_blob.GetBufferSize(),
                ),
                None,
                Some(&mut ps_liquid),
            )?;
            let mut ps_ios = None;
            gpu.d3d_device.CreatePixelShader(
                std::slice::from_raw_parts(
                    ps_ios_blob.GetBufferPointer() as *const u8,
                    ps_ios_blob.GetBufferSize(),
                ),
                None,
                Some(&mut ps_ios),
            )?;

            let cb_desc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of::<GlassParamsCBuffer>() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            let mut cbuffer = None;
            gpu.d3d_device
                .CreateBuffer(&cb_desc, None, Some(&mut cbuffer))?;

            let samp_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            let mut sampler = None;
            gpu.d3d_device
                .CreateSamplerState(&samp_desc, Some(&mut sampler))?;

            Ok(Self {
                vs: vs.unwrap(),
                ps_liquid: ps_liquid.unwrap(),
                ps_ios: ps_ios.unwrap(),
                cbuffer: cbuffer.unwrap(),
                sampler: sampler.unwrap(),
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_backdrop(
        &self,
        gpu: &GpuDevice,
        rtv: &ID3D11RenderTargetView,
        backdrop_tex: &ID3D11Texture2D,
        width: u32,
        height: u32,
        dpi_scale: f32,
        capsule_dip: pane_core::RectF,
        theme: DockTheme,
        tokens: &ThemeTokens,
    ) {
        unsafe {
            let mut srv = None;
            if gpu
                .d3d_device
                .CreateShaderResourceView(backdrop_tex, None, Some(&mut srv))
                .is_err()
            {
                return;
            }
            let srv = srv.unwrap();

            let params = GlassParamsCBuffer {
                resolution: [width as f32, height as f32],
                corner_radius: tokens.corner_radius * dpi_scale,
                refraction_strength: (tokens.refraction_strength.max(12.0)) * dpi_scale,
                tint_color: [
                    tokens.dock_bg.r,
                    tokens.dock_bg.g,
                    tokens.dock_bg.b,
                    tokens.dock_bg.a.min(0.42),
                ],
                rim_color: [1.0, 1.0, 1.0, 0.24],
                blur_radius: (tokens.blur_radius.max(5.5)) * dpi_scale,
                saturation: tokens.saturation.max(1.25),
                _pad: [0.0, 0.0],
                capsule_rect: [
                    capsule_dip.x * dpi_scale,
                    capsule_dip.y * dpi_scale,
                    capsule_dip.w * dpi_scale,
                    capsule_dip.h * dpi_scale,
                ],
            };
            gpu.d3d_context.UpdateSubresource(
                &self.cbuffer,
                0,
                None,
                &params as *const _ as *const _,
                0,
                0,
            );

            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width as f32,
                Height: height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            gpu.d3d_context
                .ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);
            gpu.d3d_context
                .OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            gpu.d3d_context.RSSetViewports(Some(&[vp]));
            gpu.d3d_context
                .IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            gpu.d3d_context.VSSetShader(&self.vs, None);
            let ps = match theme {
                DockTheme::LiquidGlass => &self.ps_liquid,
                _ => &self.ps_ios,
            };
            gpu.d3d_context.PSSetShader(ps, None);
            gpu.d3d_context
                .PSSetConstantBuffers(0, Some(&[Some(self.cbuffer.clone())]));
            gpu.d3d_context
                .PSSetShaderResources(0, Some(&[Some(srv)]));
            gpu.d3d_context
                .PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            gpu.d3d_context.Draw(3, 0);

            // Unbind SRV & RTV so D2D can draw cleanly right after
            gpu.d3d_context.PSSetShaderResources(0, Some(&[None]));
            gpu.d3d_context.OMSetRenderTargets(None, None);
        }
    }
}

unsafe fn compile_shader(
    src: &str,
    entry: windows::core::PCSTR,
    target: windows::core::PCSTR,
) -> Result<windows::Win32::Graphics::Direct3D::ID3DBlob> {
    let mut blob = None;
    let mut err = None;
    D3DCompile(
        src.as_ptr() as *const _,
        src.len(),
        None,
        None,
        None,
        entry,
        target,
        0,
        0,
        &mut blob,
        Some(&mut err),
    )?;
    Ok(blob.unwrap())
}
