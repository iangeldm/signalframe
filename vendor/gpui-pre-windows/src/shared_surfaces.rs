//! Midulive: pinta `PaintSurface` (texturas NV12 compartidas de otro
//! dispositivo D3D11, ver `gpui::SharedSurface`). Es el `paint_surface` que en
//! macOS dibuja un `CVPixelBuffer` sin copiarlo a la CPU.
//!
//! La textura se abre una vez con `OpenSharedResource` (caché por id) y se
//! dibuja con un shader propio, compilado al crear el renderer, que convierte
//! YCbCr de rango completo BT.601 a RGB. Quien produce la textura sólo la
//! reutiliza cuando nadie la retiene: el renderer guarda el `keep_alive` de los
//! frames dibujados hasta el frame siguiente, para que la GPU haya terminado
//! de leerla.

use std::{any::Any, collections::HashMap, ffi::c_void, sync::Arc};

use anyhow::{Context, Result};
use gpui::{PaintSurface, SharedSurface};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Graphics::{
            Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, D3D_SRV_DIMENSION_TEXTURE2D, Fxc::D3DCompile, ID3DBlob},
            Direct3D11::*,
            Dxgi::Common::{DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM},
        },
    },
    core::PCSTR,
};

const SHADER: &str = r#"
cbuffer SurfaceParams : register(b2) {
    float4 bounds;   // origen y tamaño en píxeles de la ventana
    float4 clip;     // máscara de contenido (origen y tamaño)
    float2 viewport;
    float2 pad;
};
Texture2D<float> t_luma : register(t2);
Texture2D<float2> t_chroma : register(t3);
SamplerState s_surface : register(s1);

struct VOut { float4 position : SV_Position; float2 uv : TEXCOORD0; };

VOut surface_vertex(uint id : SV_VertexID) {
    float2 unit = float2(id & 1, id >> 1);
    float2 pixel = bounds.xy + unit * bounds.zw;
    VOut o;
    o.position = float4(pixel / viewport * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = unit;
    return o;
}

float4 surface_fragment(VOut i) : SV_Target {
    float2 p = i.position.xy;
    if (p.x < clip.x || p.y < clip.y || p.x >= clip.x + clip.z || p.y >= clip.y + clip.w) discard;
    float y = t_luma.Sample(s_surface, i.uv);
    float2 c = t_chroma.Sample(s_surface, i.uv) - 0.5;
    float3 rgb = float3(y + 1.402 * c.y, y - 0.344136 * c.x - 0.714136 * c.y, y + 1.772 * c.x);
    return float4(saturate(rgb), 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SurfaceParams {
    bounds: [f32; 4],
    clip: [f32; 4],
    viewport: [f32; 2],
    pad: [f32; 2],
}

struct Opened {
    _texture: ID3D11Texture2D,
    luma: Option<ID3D11ShaderResourceView>,
    chroma: Option<ID3D11ShaderResourceView>,
    handle: isize,
    last_frame: u64,
}

/// Frames sin dibujarse tras los que se suelta una textura abierta.
const EVICT_AFTER: u64 = 60;

pub(crate) struct SharedSurfaces {
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    params: ID3D11Buffer,
    sampler: Option<ID3D11SamplerState>,
    blend: ID3D11BlendState,
    opened: HashMap<u64, Opened>,
    frame: u64,
    /// Lo dibujado en el frame actual y en el anterior.
    holding: Vec<Arc<dyn Any + Send + Sync>>,
    held: Vec<Arc<dyn Any + Send + Sync>>,
    warned: bool,
}

fn compile(entry: &str, target: &str) -> Result<ID3DBlob> {
    let entry = std::ffi::CString::new(entry)?;
    let target = std::ffi::CString::new(target)?;
    let mut code = None;
    let mut errors: Option<ID3DBlob> = None;
    let result = unsafe {
        D3DCompile(
            SHADER.as_ptr().cast(),
            SHADER.len(),
            PCSTR(c"midulive_surface.hlsl".as_ptr().cast()),
            None,
            None,
            PCSTR(entry.as_ptr().cast()),
            PCSTR(target.as_ptr().cast()),
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(e) = result {
        let detail = errors
            .map(|blob| unsafe {
                String::from_utf8_lossy(std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()))
                    .into_owned()
            })
            .unwrap_or_default();
        anyhow::bail!("{e}: {detail}");
    }
    code.context("shader vacío")
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) }
}

impl SharedSurfaces {
    pub(crate) fn new(device: &ID3D11Device) -> Result<Self> {
        let vs = compile("surface_vertex", "vs_4_1")?;
        let ps = compile("surface_fragment", "ps_4_1")?;
        unsafe {
            let mut vertex = None;
            device.CreateVertexShader(bytes(&vs), None, Some(&mut vertex))?;
            let mut pixel = None;
            device.CreatePixelShader(bytes(&ps), None, Some(&mut pixel))?;
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: size_of::<SurfaceParams>() as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut params = None;
            device.CreateBuffer(&desc, None, Some(&mut params))?;
            let sampler_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: D3D11_FLOAT32_MAX,
                ..Default::default()
            };
            let mut sampler = None;
            device.CreateSamplerState(&sampler_desc, Some(&mut sampler))?;
            // Opaco: el preview es una imagen sin transparencia.
            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
            let mut blend = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend))?;
            Ok(Self {
                vertex: vertex.context("vertex shader")?,
                pixel: pixel.context("pixel shader")?,
                params: params.context("constant buffer")?,
                sampler,
                blend: blend.context("blend state")?,
                opened: HashMap::new(),
                frame: 0,
                holding: Vec::new(),
                held: Vec::new(),
                warned: false,
            })
        }
    }

    /// Al empezar a dibujar un frame: suelta lo que se dibujó hace dos frames
    /// y las texturas que llevan tiempo sin usarse.
    pub(crate) fn begin_frame(&mut self) {
        self.frame += 1;
        self.held = std::mem::take(&mut self.holding);
        let frame = self.frame;
        self.opened.retain(|_, o| frame - o.last_frame <= EVICT_AFTER);
    }

    fn open(&mut self, device: &ID3D11Device, surface: &SharedSurface) -> Option<&Opened> {
        let stale = self.opened.get(&surface.id).is_some_and(|o| o.handle != surface.handle);
        if stale {
            self.opened.remove(&surface.id);
        }
        if !self.opened.contains_key(&surface.id) {
            let opened = unsafe {
                let mut texture: Option<ID3D11Texture2D> = None;
                device
                    .OpenSharedResource(HANDLE(surface.handle as *mut c_void), &mut texture)
                    .ok()
                    .and(texture)
                    .and_then(|texture| {
                        let view = |format| {
                            let desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                                Format: format,
                                ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
                                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                                    Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                                },
                            };
                            let mut srv = None;
                            device.CreateShaderResourceView(&texture, Some(&desc), Some(&mut srv)).ok().and(srv)
                        };
                        let (luma, chroma) = (view(DXGI_FORMAT_R8_UNORM)?, view(DXGI_FORMAT_R8G8_UNORM)?);
                        Some(Opened {
                            _texture: texture,
                            luma: Some(luma),
                            chroma: Some(chroma),
                            handle: surface.handle,
                            last_frame: 0,
                        })
                    })
            };
            match opened {
                Some(opened) => {
                    self.opened.insert(surface.id, opened);
                }
                None => {
                    gpui::SHARED_SURFACE_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
                    if !self.warned {
                        self.warned = true;
                        log::warn!("No se pudo abrir una superficie compartida ({}×{})", surface.width, surface.height);
                    }
                    return None;
                }
            }
        }
        let frame = self.frame;
        let opened = self.opened.get_mut(&surface.id)?;
        opened.last_frame = frame;
        Some(opened)
    }

    pub(crate) fn draw(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        surfaces: &[PaintSurface],
        viewport: [f32; 2],
    ) -> Result<()> {
        for paint in surfaces {
            let surface = &paint.surface;
            self.holding.push(surface.keep_alive.clone());
            let Some(opened) = self.open(device, surface) else { continue };
            let views = [opened.luma.clone(), opened.chroma.clone()];
            let b = paint.bounds;
            let m = paint.content_mask.bounds;
            let params = SurfaceParams {
                bounds: [b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0],
                clip: [m.origin.x.0, m.origin.y.0, m.size.width.0, m.size.height.0],
                viewport,
                pad: [0.0; 2],
            };
            unsafe {
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(&self.params, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
                std::ptr::write(mapped.pData.cast::<SurfaceParams>(), params);
                context.Unmap(&self.params, 0);
                let params = Some(self.params.clone());
                context.VSSetConstantBuffers(2, Some(std::slice::from_ref(&params)));
                context.PSSetConstantBuffers(2, Some(std::slice::from_ref(&params)));
                context.PSSetShaderResources(2, Some(&views));
                context.PSSetSamplers(1, Some(std::slice::from_ref(&self.sampler)));
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                context.VSSetShader(&self.vertex, None);
                context.PSSetShader(&self.pixel, None);
                context.OMSetBlendState(&self.blend, None, 0xFFFF_FFFF);
                context.Draw(4, 0);
                // Las vistas no se quedan enlazadas: la textura puede cerrarse.
                context.PSSetShaderResources(2, Some(&[None, None]));
            }
        }
        Ok(())
    }
}
