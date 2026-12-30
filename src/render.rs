use crate::R;
use windows::{
    core::{s, Interface, PCSTR},
    Graphics::{Capture::Direct3D11CaptureFrame, DirectX::Direct3D11::IDirect3DDevice},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::{Fxc::*, *},
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        System::WinRT::Direct3D11::*,
    },
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub frame_w: i32,
    pub frame_h: i32,
}
impl Crop {
    fn code(self, fast: bool) -> String {
        format!("#define FAST {}\n#define ORIGIN float2({}.0,{}.0)\n#define SIZE float2({}.0,{}.0)\n#define INV_TEX (1.0/float2({}.0,{}.0))\n{}",fast as i32,self.left,self.top,self.width,self.height,self.frame_w,self.frame_h,include_str!("spatial.hlsl"))
    }
}
unsafe fn compile(code: &str, entry: PCSTR, stage: PCSTR) -> R<Vec<u8>> {
    let mut blob = None;
    let mut errors = None;
    if let Err(e) = D3DCompile(
        code.as_ptr().cast(),
        code.len(),
        PCSTR::null(),
        None,
        None,
        entry,
        stage,
        D3DCOMPILE_OPTIMIZATION_LEVEL3,
        0,
        &mut blob,
        Some(&mut errors),
    ) {
        if let Some(b) = errors {
            return Err(String::from_utf8_lossy(std::slice::from_raw_parts(
                b.GetBufferPointer().cast(),
                b.GetBufferSize(),
            ))
            .into_owned()
            .into());
        }
        return Err(e.into());
    }
    let b = blob.ok_or("Empty shader")?;
    Ok(std::slice::from_raw_parts(b.GetBufferPointer().cast(), b.GetBufferSize()).to_vec())
}
pub struct Renderer {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    chain: IDXGISwapChain,
    rt: ID3D11RenderTargetView,
    bars: bool,
    copy: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,

    pub crop: Crop,
}
impl Renderer {
    pub unsafe fn new(hwnd: HWND, w: i32, h: i32, crop: Crop, fast: bool) -> R<Self> {
        let code = crop.code(fast);
        let vs = compile(&code, s!("vsMain"), s!("vs_5_0"))?;
        let ps = compile(&code, s!("psMain"), s!("ps_5_0"))?;
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: w as u32,
                Height: h as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            OutputWindow: hwnd,
            Windowed: TRUE,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            Flags: 0,
        };
        let (mut chain, mut device, mut ctx) = (None, None, None);
        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&desc),
            Some(&mut chain),
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
        let device = device.ok_or("No device")?;
        let chain = chain.ok_or("No swap chain")?;
        let ctx = ctx.ok_or("No context")?;
        let dx: IDXGIDevice = device.cast()?;
        dx.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)?;

        let back: ID3D11Texture2D = chain.GetBuffer(0)?;
        let (mut rt, mut vert, mut pixel, mut sampler) = (None, None, None, None);
        device.CreateRenderTargetView(&back, None, Some(&mut rt))?;
        device.CreateVertexShader(&vs, None, Some(&mut vert))?;
        device.CreatePixelShader(&ps, None, Some(&mut pixel))?;
        let sd = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            ..Default::default()
        };
        device.CreateSamplerState(&sd, Some(&mut sampler))?;
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        ctx.VSSetShader(vert.as_ref(), None);
        ctx.PSSetShader(pixel.as_ref(), None);
        ctx.PSSetSamplers(0, Some(&[sampler]));
        let factor = (w as f32 / crop.width as f32).min(h as f32 / crop.height as f32);
        let cw = (factor * crop.width as f32).round().min(w as f32);
        let ch = (factor * crop.height as f32).round().min(h as f32);
        ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
            TopLeftX: ((w as f32 - cw) * 0.5).floor(),
            TopLeftY: ((h as f32 - ch) * 0.5).floor(),
            Width: cw,
            Height: ch,
            MaxDepth: 1.,
            MinDepth: 0.,
        }]));
        Ok(Self {
            device,
            ctx,
            chain,
            bars: cw < w as f32 || ch < h as f32,
            rt: rt.ok_or("No output view")?,
            copy: None,

            crop,
        })
    }
    pub unsafe fn capture_device(&self) -> R<IDirect3DDevice> {
        let dx: IDXGIDevice = self.device.cast()?;
        Ok(CreateDirect3D11DeviceFromDXGIDevice(&dx)?.cast()?)
    }
    pub unsafe fn draw(&mut self, frame: &Direct3D11CaptureFrame) -> R<bool> {
        let surf = frame.Surface()?;
        let tex: ID3D11Texture2D = surf
            .cast::<IDirect3DDxgiInterfaceAccess>()?
            .GetInterface()?;
        self.draw_texture(&tex)?;
        let status = self.chain.Present(0, DXGI_PRESENT_DO_NOT_WAIT);
        if status == DXGI_ERROR_WAS_STILL_DRAWING {
            return Ok(false);
        }
        status.ok()?;
        Ok(true)
    }
    unsafe fn draw_texture(&mut self, tex: &ID3D11Texture2D) -> R<()> {
        let mut td = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut td);
        if td.Width != self.crop.frame_w as u32
            || td.Height != self.crop.frame_h as u32
            || td.Format != DXGI_FORMAT_B8G8R8A8_UNORM
        {
            return Err("Capture surface changed. Restart scaling.".into());
        }
        let mut view = None;
        if td.BindFlags & D3D11_BIND_SHADER_RESOURCE.0 as u32 != 0 && self.copy.is_none() {
            if self
                .device
                .CreateShaderResourceView(tex, None, Some(&mut view))
                .is_err()
            {
                view = None;
            }
        }
        if view.is_none() {
            if self.copy.is_none() {
                td.Usage = D3D11_USAGE_DEFAULT;
                td.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
                td.MiscFlags = 0;
                td.CPUAccessFlags = 0;
                let mut t = None;
                self.device.CreateTexture2D(&td, None, Some(&mut t))?;
                let t = t.ok_or("Cannot allocate the GPU copy")?;
                let mut v = None;
                self.device
                    .CreateShaderResourceView(&t, None, Some(&mut v))?;
                self.copy = Some((t, v.ok_or("Cannot sample the GPU copy")?));
            }
            let (t, v) = self.copy.as_ref().ok_or("Missing copy")?;
            self.ctx.CopyResource(t, tex);
            view = Some(v.clone());
        }
        self.ctx
            .OMSetRenderTargets(Some(&[Some(self.rt.clone())]), None);
        if self.bars {
            self.ctx.ClearRenderTargetView(&self.rt, &[0., 0., 0., 1.]);
        }
        self.ctx.PSSetShaderResources(0, Some(&[view]));
        self.ctx.Draw(3, 0);
        self.ctx.PSSetShaderResources(0, Some(&[None]));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shader_compilation() {
        for fast in [true, false] {
            let code = Crop {
                left: 1,
                top: 31,
                width: 1600,
                height: 900,
                frame_w: 1602,
                frame_h: 932,
            }
            .code(fast);
            unsafe {
                for (entry, stage) in [(s!("vsMain"), s!("vs_5_0")), (s!("psMain"), s!("ps_5_0"))] {
                    let bin = compile(&code, entry, stage).unwrap();
                    assert_eq!(&bin[..4], b"DXBC")
                }
            }
        }
    }
}

// This test has no capture input. Read back only our own synthetic framebuffer.
#[cfg(all(test, feature = "render-test"))]
#[test]
fn software_render() -> R<()> {
    use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("Synthetic"),
            WS_POPUP,
            0,
            0,
            1920,
            1080,
            None,
            None,
            None,
            None,
        )?;
        let crop = Crop {
            left: 0,
            top: 0,
            width: 1600,
            height: 900,
            frame_w: 1600,
            frame_h: 900,
        };
        let data = std::fs::read("evaluation/input.bgra")?;
        assert_eq!(data.len(), 1600 * 900 * 4);
        for fast in [true, false] {
            let mut engine = Renderer::new(hwnd, 1920, 1080, crop, fast)?;
            let mut desc = D3D11_TEXTURE2D_DESC {
                Width: 1600,
                Height: 900,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let src = D3D11_SUBRESOURCE_DATA {
                pSysMem: data.as_ptr().cast(),
                SysMemPitch: 6400,
                SysMemSlicePitch: 0,
            };
            let mut texture = None;
            engine
                .device
                .CreateTexture2D(&desc, Some(&src), Some(&mut texture))?;
            engine.draw_texture(&texture.unwrap())?;
            let back: ID3D11Texture2D = engine.chain.GetBuffer(0)?;
            back.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut stage = None;
            engine
                .device
                .CreateTexture2D(&desc, None, Some(&mut stage))?;
            let stage = stage.unwrap();
            engine.ctx.CopyResource(&stage, &back);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            engine
                .ctx
                .Map(&stage, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let mut pixels = vec![];
            for row in 0..1080 {
                pixels.extend_from_slice(std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add(row * mapped.RowPitch as usize),
                    7680,
                ))
            }
            engine.ctx.Unmap(&stage, 0);
            assert!(pixels.iter().any(|&p| p > 10 && p < 240));
            let filename = if fast {
                "evaluation/fast.bgra"
            } else {
                "evaluation/balanced.bgra"
            };
            std::fs::write(filename, pixels)?;
        }
        DestroyWindow(hwnd)?;
    }
    Ok(())
}
