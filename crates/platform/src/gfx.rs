//! Direct3D 11: un único dispositivo para captura, composición, codificación y
//! preview, texturas con sus vistas y el pipeline de capas del compositor.
//!
//! El contexto inmediato está protegido para varios hilos
//! (`ID3D11Multithread`); las secuencias que cambian el estado del pipeline
//! (un pase de render entero) se hacen además con `Device::lock` tomado, para
//! que nadie cambie los destinos o los shaders a mitad.

use std::collections::BTreeMap;
use parking_lot::{ReentrantMutex, ReentrantMutexGuard};
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::{HMODULE, LUID};
use windows::core::BOOL;
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIAdapter1, IDXGIDevice, IDXGIFactory1};
use windows::core::{Interface, PCSTR};

/// Dimensión máxima de textura 2D en Direct3D 11.
pub const MAX_TEXTURE_SIZE: usize = 16384;

/// Datos del adaptador gráfico.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdapterInfo {
    pub name: String,
    pub luid: u64,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_vram: u64,
    pub shared_memory: u64,
    /// Es el rasterizador por software (WARP).
    pub software: bool,
}

struct DeviceInner {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    adapter: AdapterInfo,
    lock: ReentrantMutex<()>,
    nv12_render: bool,
    /// Pérdida simulada (`simulate_loss`, para probar la recuperación).
    simulated_lost: std::sync::atomic::AtomicBool,
}

/// Dispositivo Direct3D 11 compartido por todo el proceso.
#[derive(Clone)]
pub struct Device(Arc<DeviceInner>);

// SAFETY: el dispositivo D3D11 es thread-safe y el contexto inmediato tiene
// activada la protección multihilo (`SetMultithreadProtected`); las secuencias
// de estado se serializan con `lock`.
unsafe impl Send for Device {}
// SAFETY: ver `Send`.
unsafe impl Sync for Device {}

static SHARED: OnceLock<parking_lot::Mutex<Option<Device>>> = OnceLock::new();

fn luid(l: LUID) -> u64 {
    ((l.HighPart as u32 as u64) << 32) | l.LowPart as u64
}

fn adapter_info(adapter: &IDXGIAdapter) -> AdapterInfo {
    // SAFETY: adaptador válido; sólo lee su descripción.
    let Ok(desc) = (unsafe { adapter.GetDesc() }) else { return AdapterInfo::default() };
    AdapterInfo {
        name: crate::from_wide(&desc.Description),
        luid: luid(desc.AdapterLuid),
        vendor_id: desc.VendorId,
        device_id: desc.DeviceId,
        dedicated_vram: desc.DedicatedVideoMemory as u64,
        shared_memory: desc.SharedSystemMemory as u64,
        software: desc.VendorId == 0x1414 && desc.DeviceId == 0x8c,
    }
}

/// Adaptadores del sistema (en el orden de DXGI: el primero es el principal).
pub fn adapters() -> Vec<AdapterInfo> {
    // SAFETY: crea una fábrica DXGI y enumera; sin punteros propios.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return Vec::new() };
        let mut out = Vec::new();
        for index in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(index) else { break };
            if let Ok(adapter) = adapter.cast::<IDXGIAdapter>() {
                out.push(adapter_info(&adapter));
            }
        }
        out
    }
}

fn create(warp: bool) -> Option<Device> {
    crate::com::ensure();
    let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1];
    // WARP no admite la interfaz de vídeo: pedirla hace fallar la creación.
    let video = if warp { D3D11_CREATE_DEVICE_FLAG(0) } else { D3D11_CREATE_DEVICE_VIDEO_SUPPORT };
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | video;
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    let mut level = D3D_FEATURE_LEVEL::default();
    // SAFETY: parámetros válidos; las salidas son variables locales. El
    // adaptador 0 es el mismo que usa la interfaz (GPUI), para que el preview se
    // pueda compartir sin copias.
    let created = unsafe {
        if warp {
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )
        } else {
            let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
            let adapter: IDXGIAdapter1 = factory.EnumAdapters1(0).ok()?;
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )
        }
    };
    if let Err(e) = created {
        log::warn!("Direct3D 11: no se pudo crear el dispositivo{}: {e}", if warp { " WARP" } else { "" });
        return None;
    }
    let (device, context) = (device?, context?);
    // SAFETY: interfaces válidas recién creadas.
    unsafe {
        if let Ok(mt) = context.cast::<ID3D11Multithread>() {
            let _ = mt.SetMultithreadProtected(true);
        }
        if let Ok(dxgi) = device.cast::<IDXGIDevice>() {
            // Prioridad alta de la GPU (como OBS): la composición no espera a otros procesos.
            let _ = dxgi.SetGPUThreadPriority(7);
        }
    }
    // SAFETY: dispositivo válido; consultas de solo lectura.
    let adapter = unsafe { device.cast::<IDXGIDevice>().ok().and_then(|d| d.GetAdapter().ok()) }
        .map(|a| adapter_info(&a))
        .unwrap_or_default();
    let nv12_render = {
        // SAFETY: dispositivo válido y formato constante.
        let support = unsafe { device.CheckFormatSupport(DXGI_FORMAT_NV12) }.unwrap_or(0);
        support & D3D11_FORMAT_SUPPORT_RENDER_TARGET.0 as u32 != 0
    };
    log::info!(
        "Direct3D 11: {} (nivel {:#x}, NV12 como destino: {})",
        adapter.name,
        level.0,
        if nv12_render { "sí" } else { "no" }
    );
    Some(Device(Arc::new(DeviceInner { device, context, adapter, lock: ReentrantMutex::new(()), nv12_render, simulated_lost: Default::default() })))
}

impl Device {
    /// El dispositivo del proceso (se crea la primera vez; si se pierde, se
    /// vuelve a crear). `SIGNALFRAME_WARP=1` usa el rasterizador por software.
    pub fn shared() -> Option<Device> {
        let slot = SHARED.get_or_init(Default::default);
        let mut guard = slot.lock();
        if let Some(device) = guard.as_ref()
            && !device.is_lost()
        {
            return Some(device.clone());
        }
        let warp = std::env::var_os("SIGNALFRAME_WARP").is_some_and(|v| v == "1");
        let device = create(warp).or_else(|| (!warp).then(|| create(true)).flatten());
        *guard = device.clone();
        device
    }

    /// El dispositivo se ha perdido (TDR, controlador actualizado…).
    pub fn is_lost(&self) -> bool {
        if self.0.simulated_lost.load(std::sync::atomic::Ordering::Relaxed) {
            return true;
        }
        // SAFETY: dispositivo válido.
        unsafe { self.0.device.GetDeviceRemovedReason() }.is_err()
    }

    /// Da el dispositivo por perdido sin perderlo (pruebas de la recuperación,
    /// `--selftest --lose-gpu-at`): `shared()` creará otro y quien use éste
    /// debe rehacer lo suyo, como tras un TDR real.
    pub fn simulate_loss(&self) {
        self.0.simulated_lost.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn adapter(&self) -> &AdapterInfo {
        &self.0.adapter
    }

    /// ¿Se puede dibujar directamente en los planos de una textura NV12?
    pub fn nv12_render(&self) -> bool {
        self.0.nv12_render
    }

    /// Serializa una secuencia de órdenes que cambian el estado del pipeline.
    pub fn lock(&self) -> ReentrantMutexGuard<'_, ()> {
        self.0.lock.lock()
    }

    pub(crate) fn raw(&self) -> &ID3D11Device {
        &self.0.device
    }

    pub(crate) fn context(&self) -> &ID3D11DeviceContext {
        &self.0.context
    }

    /// Identificador estable del dispositivo (para cachés).
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
}

// ---------- Texturas ----------

/// Formato de una vista de textura.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Bgra,
    R8,
    Rg8,
    Nv12,
}

impl Format {
    pub(crate) fn dxgi(self) -> DXGI_FORMAT {
        match self {
            Format::Bgra => DXGI_FORMAT_B8G8R8A8_UNORM,
            Format::R8 => DXGI_FORMAT_R8_UNORM,
            Format::Rg8 => DXGI_FORMAT_R8G8_UNORM,
            Format::Nv12 => DXGI_FORMAT_NV12,
        }
    }
}

struct TextureInner {
    /// Mantiene viva la textura de las vistas.
    _resource: ID3D11Texture2D,
    srv: Option<ID3D11ShaderResourceView>,
    rtv: Option<ID3D11RenderTargetView>,
    width: usize,
    height: usize,
    format: Format,
}

/// Vista de una textura (o de un plano de una NV12) para leerla en un shader
/// y, si se puede, dibujar en ella.
#[derive(Clone)]
pub struct Texture(Arc<TextureInner>);

// SAFETY: las vistas y recursos D3D11 son objetos COM thread-safe (el
// dispositivo es libre de hilos); sólo se usan con el contexto protegido.
unsafe impl Send for Texture {}
// SAFETY: ver `Send`.
unsafe impl Sync for Texture {}

impl Texture {
    pub fn width(&self) -> usize {
        self.0.width
    }

    pub fn height(&self) -> usize {
        self.0.height
    }

    pub fn format(&self) -> Format {
        self.0.format
    }

    /// Identidad del recurso (dos vistas de la misma textura comparten recurso).
    pub fn ptr(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }

    /// Vista de `resource` con formato `format` (en una NV12, R8 = luma y
    /// RG8 = croma a media resolución).
    pub(crate) fn view(
        device: &Device,
        resource: &ID3D11Texture2D,
        format: Format,
        width: usize,
        height: usize,
        render: bool,
    ) -> Option<Self> {
        let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: format.dxgi(),
            ViewDimension: windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
            },
        };
        let mut srv = None;
        // SAFETY: recurso válido del mismo dispositivo y descripción local.
        unsafe { device.raw().CreateShaderResourceView(resource, Some(&srv_desc), Some(&mut srv)) }.ok()?;
        let rtv = if render {
            let rtv_desc = D3D11_RENDER_TARGET_VIEW_DESC {
                Format: format.dxgi(),
                ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_RTV { MipSlice: 0 } },
            };
            let mut rtv = None;
            // SAFETY: ver arriba.
            unsafe { device.raw().CreateRenderTargetView(resource, Some(&rtv_desc), Some(&mut rtv)) }.ok()?;
            rtv
        } else {
            None
        };
        Some(Self(Arc::new(TextureInner { _resource: resource.clone(), srv, rtv, width, height, format })))
    }
}

/// Crea una textura 2D en la GPU.
pub(crate) fn create_texture(device: &Device, format: Format, width: usize, height: usize, render: bool) -> Option<ID3D11Texture2D> {
    create_texture_ex(device, format, width, height, render, false)
}

/// Como `create_texture`; con `shared`, otro dispositivo del mismo adaptador
/// (la interfaz) puede abrirla con `OpenSharedResource`.
pub(crate) fn create_texture_ex(
    device: &Device,
    format: Format,
    width: usize,
    height: usize,
    render: bool,
    shared: bool,
) -> Option<ID3D11Texture2D> {
    if !(1..=MAX_TEXTURE_SIZE).contains(&width) || !(1..=MAX_TEXTURE_SIZE).contains(&height) {
        return None;
    }
    let render = render && (format != Format::Nv12 || device.nv12_render());
    let mut bind = D3D11_BIND_SHADER_RESOURCE.0 as u32;
    if render {
        bind |= D3D11_BIND_RENDER_TARGET.0 as u32;
    }
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width as u32,
        Height: height as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: format.dxgi(),
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind,
        CPUAccessFlags: 0,
        MiscFlags: if shared { D3D11_RESOURCE_MISC_SHARED.0 as u32 } else { 0 },
    };
    let mut texture = None;
    // SAFETY: descripción local válida (tamaños comprobados) y salida local.
    unsafe { device.raw().CreateTexture2D(&desc, None, Some(&mut texture)) }.ok()?;
    texture
}

/// Textura privada de la GPU en la que se dibuja y que luego se lee.
pub fn private_texture(device: &Device, format: Format, width: usize, height: usize) -> Option<Texture> {
    let resource = create_texture(device, format, width, height, true)?;
    Texture::view(device, &resource, format, width, height, true)
}

// ---------- Escalado NV12 (procesador de vídeo) ----------

/// Escala texturas NV12 a un tamaño fijo con el procesador de vídeo de la GPU
/// (lo que hacía VideoToolbox al recibir frames de otro tamaño).
pub(crate) struct Scaler {
    device: Device,
    video: ID3D11VideoDevice,
    context: ID3D11VideoContext,
    processor: ID3D11VideoProcessor,
    enumerator: ID3D11VideoProcessorEnumerator,
    input: (u32, u32),
    output: (u32, u32),
    /// Giro en sentido horario (0, 90, 180 o 270 grados).
    rotation: u32,
}

// SAFETY: ver `Device` (objetos COM de un dispositivo libre de hilos, usados con el contexto protegido).
unsafe impl Send for Scaler {}

impl Scaler {
    pub(crate) fn new(device: &Device, input: (u32, u32), output: (u32, u32)) -> Option<Self> {
        Self::rotated(device, input, output, 0)
    }

    /// Escala y gira `rotation` grados en sentido horario (`output` ya va girado).
    pub(crate) fn rotated(device: &Device, input: (u32, u32), output: (u32, u32), rotation: u32) -> Option<Self> {
        let video: ID3D11VideoDevice = device.raw().cast().ok()?;
        let context: ID3D11VideoContext = device.context().cast().ok()?;
        let desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: windows::Win32::Graphics::Dxgi::Common::DXGI_RATIONAL { Numerator: 30, Denominator: 1 },
            InputWidth: input.0,
            InputHeight: input.1,
            OutputFrameRate: windows::Win32::Graphics::Dxgi::Common::DXGI_RATIONAL { Numerator: 30, Denominator: 1 },
            OutputWidth: output.0,
            OutputHeight: output.1,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_QUALITY,
        };
        // SAFETY: descripción local válida; interfaces del mismo dispositivo.
        unsafe {
            let enumerator = video.CreateVideoProcessorEnumerator(&desc).ok()?;
            let processor = video.CreateVideoProcessor(&enumerator, 0).ok()?;
            Some(Self { device: device.clone(), video, context, processor, enumerator, input, output, rotation })
        }
    }

    pub(crate) fn sizes(&self) -> ((u32, u32), (u32, u32)) {
        (self.input, self.output)
    }

    /// Escala `src` (NV12 de tamaño `input`) sobre `dst` (NV12 de tamaño `output`).
    pub(crate) fn run(&self, src: &ID3D11Texture2D, dst: &ID3D11Texture2D) -> bool {
        let _lock = self.device.lock();
        let in_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } },
        };
        let out_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } },
        };
        // SAFETY: texturas del mismo dispositivo con los tamaños con los que se creó
        // el procesador; las vistas viven durante la llamada.
        unsafe {
            let mut input = None;
            let mut output = None;
            if self.video.CreateVideoProcessorInputView(src, &self.enumerator, &in_desc, Some(&mut input)).is_err()
                || self.video.CreateVideoProcessorOutputView(dst, &self.enumerator, &out_desc, Some(&mut output)).is_err()
            {
                return false;
            }
            let (Some(input), Some(output)) = (input, output) else { return false };
            let stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                OutputIndex: 0,
                InputFrameOrField: 0,
                PastFrames: 0,
                FutureFrames: 0,
                ppPastSurfaces: std::ptr::null_mut(),
                pInputSurface: std::mem::ManuallyDrop::new(Some(input)),
                ppFutureSurfaces: std::ptr::null_mut(),
                ppPastSurfacesRight: std::ptr::null_mut(),
                pInputSurfaceRight: std::mem::ManuallyDrop::new(None),
                ppFutureSurfacesRight: std::ptr::null_mut(),
            };
            let mut streams = [stream];
            let rotation = match self.rotation {
                90 => D3D11_VIDEO_PROCESSOR_ROTATION_90,
                180 => D3D11_VIDEO_PROCESSOR_ROTATION_180,
                270 => D3D11_VIDEO_PROCESSOR_ROTATION_270,
                _ => D3D11_VIDEO_PROCESSOR_ROTATION_IDENTITY,
            };
            self.context.VideoProcessorSetStreamRotation(&self.processor, 0, self.rotation != 0, rotation);
            let ok = self.context.VideoProcessorBlt(&self.processor, &output, 0, &streams).is_ok();
            std::mem::ManuallyDrop::drop(&mut streams[0].pInputSurface);
            ok
        }
    }
}

// ---------- Pipeline de capas ----------

/// Compila `entry` de `source` para `target` (`vs_5_0`, `ps_5_0`). Cada shader
/// se compila una sola vez por proceso y de uno en uno: `d3dcompiler_47` corrompe
/// memoria cuando varios hilos compilan a la vez.
fn compile(source: &str, entry: &str, target: &str) -> Result<Vec<u8>, String> {
    static CACHE: parking_lot::Mutex<BTreeMap<(String, String, String), Vec<u8>>> = parking_lot::Mutex::new(BTreeMap::new());
    let key = (source.to_string(), entry.to_string(), target.to_string());
    let mut cache = CACHE.lock();
    if let Some(code) = cache.get(&key) {
        return Ok(code.clone());
    }
    let code = compile_now(source, entry, target)?;
    cache.insert(key, code.clone());
    Ok(code)
}

fn compile_now(source: &str, entry: &str, target: &str) -> Result<Vec<u8>, String> {
    let entry = std::ffi::CString::new(entry).map_err(|e| e.to_string())?;
    let target = std::ffi::CString::new(target).map_err(|e| e.to_string())?;
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    // SAFETY: fuente, nombres y salidas válidos durante la llamada.
    let result = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR(c"signalframe.hlsl".as_ptr().cast()),
            None,
            None,
            PCSTR(entry.as_ptr().cast()),
            PCSTR(target.as_ptr().cast()),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    let text = |blob: &ID3DBlob| {
        // SAFETY: el blob da su puntero y su tamaño, válidos mientras viva.
        unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }.to_vec()
    };
    match (result, code) {
        (Ok(()), Some(code)) => Ok(text(&code)),
        (result, _) => Err(errors
            .map(|e| String::from_utf8_lossy(&text(&e)).into_owned())
            .unwrap_or_else(|| format!("{result:?}"))),
    }
}

/// Recursos del compositor: shaders, estados y buffers de constantes.
#[derive(Clone)]
pub struct Renderer(Arc<RendererInner>);

struct RendererInner {
    device: Device,
    layer_vs: ID3D11VertexShader,
    layer_ps: ID3D11PixelShader,
    box_vs: ID3D11VertexShader,
    box_ps: ID3D11PixelShader,
    blend: ID3D11BlendState,
    opaque: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    uniforms: ID3D11Buffer,
    params: ID3D11Buffer,
}

// SAFETY: ver `Device` (objetos COM de un dispositivo libre de hilos).
unsafe impl Send for Renderer {}
// SAFETY: ver `Device`.
unsafe impl Sync for Renderer {}

fn constant_buffer(device: &Device, size: usize) -> Option<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: size.next_multiple_of(16) as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: 0,
        StructureByteStride: 0,
    };
    let mut buffer = None;
    // SAFETY: descripción local; salida local.
    unsafe { device.raw().CreateBuffer(&desc, None, Some(&mut buffer)) }.ok()?;
    buffer
}

impl Renderer {
    /// Compila `hlsl` (con `layer_vertex`, `layer_fragment`, `box_vertex` y
    /// `box_fragment`) y prepara los estados. `uniforms` es el tamaño en bytes
    /// de los uniformes de cada capa.
    pub fn new(device: &Device, hlsl: &str, uniforms: usize) -> Result<Self, String> {
        let d = device.raw();
        let layer_vs = compile(hlsl, "layer_vertex", "vs_5_0")?;
        let layer_ps = compile(hlsl, "layer_fragment", "ps_5_0")?;
        let box_vs = compile(hlsl, "box_vertex", "vs_5_0")?;
        let box_ps = compile(hlsl, "box_fragment", "ps_5_0")?;
        let err = |e: windows::core::Error| e.to_string();
        // SAFETY: bytecode recién compilado y descripciones locales.
        unsafe {
            let (mut lvs, mut lps, mut bvs, mut bps) = (None, None, None, None);
            d.CreateVertexShader(&layer_vs, None, Some(&mut lvs)).map_err(err)?;
            d.CreatePixelShader(&layer_ps, None, Some(&mut lps)).map_err(err)?;
            d.CreateVertexShader(&box_vs, None, Some(&mut bvs)).map_err(err)?;
            d.CreatePixelShader(&box_ps, None, Some(&mut bps)).map_err(err)?;

            // Mezcla "source-over" con color premultiplicado.
            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            d.CreateBlendState(&blend_desc, Some(&mut blend)).map_err(err)?;
            blend_desc.RenderTarget[0].BlendEnable = false.into();
            let mut opaque = None;
            d.CreateBlendState(&blend_desc, Some(&mut opaque)).map_err(err)?;

            let raster_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                FrontCounterClockwise: false.into(),
                DepthBias: 0,
                DepthBiasClamp: 0.0,
                SlopeScaledDepthBias: 0.0,
                DepthClipEnable: true.into(),
                ScissorEnable: false.into(),
                MultisampleEnable: false.into(),
                AntialiasedLineEnable: false.into(),
            };
            let mut rasterizer = None;
            d.CreateRasterizerState(&raster_desc, Some(&mut rasterizer)).map_err(err)?;

            let sampler_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MipLODBias: 0.0,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                BorderColor: [0.0; 4],
                MinLOD: 0.0,
                MaxLOD: f32::MAX,
            };
            let mut sampler = None;
            d.CreateSamplerState(&sampler_desc, Some(&mut sampler)).map_err(err)?;

            let uniforms = constant_buffer(device, uniforms).ok_or("buffer de uniformes")?;
            let params = constant_buffer(device, 16).ok_or("buffer de parámetros")?;
            Ok(Self(Arc::new(RendererInner {
                device: device.clone(),
                layer_vs: lvs.ok_or("vertex shader")?,
                layer_ps: lps.ok_or("pixel shader")?,
                box_vs: bvs.ok_or("vertex shader de reducción")?,
                box_ps: bps.ok_or("pixel shader de reducción")?,
                blend: blend.ok_or("blend")?,
                opaque: opaque.ok_or("blend opaco")?,
                rasterizer: rasterizer.ok_or("rasterizer")?,
                sampler: sampler.ok_or("sampler")?,
                uniforms,
                params,
            })))
        }
    }

    pub fn device(&self) -> &Device {
        &self.0.device
    }

    /// Empieza un pase sobre `target` (borrándolo con `clear` si se da).
    /// Mientras viva el pase, nadie más cambia el estado del contexto.
    pub fn pass<'a>(&'a self, target: &'a Texture, clear: Option<[f32; 4]>, blend: bool) -> Option<Pass<'a>> {
        let rtv = target.0.rtv.as_ref()?;
        let guard = self.0.device.lock();
        let ctx = self.0.device.context();
        let viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: target.width() as f32,
            Height: target.height() as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: vistas y estados válidos del mismo dispositivo; el contexto
        // está protegido y la secuencia, serializada con `guard`.
        unsafe {
            if let Some(color) = clear {
                ctx.ClearRenderTargetView(rtv, &color);
            }
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.OMSetBlendState(if blend { &self.0.blend } else { &self.0.opaque }, None, 0xffff_ffff);
            ctx.RSSetViewports(Some(&[viewport]));
            ctx.RSSetState(&self.0.rasterizer);
            ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.IASetInputLayout(None);
            ctx.PSSetSamplers(0, Some(&[Some(self.0.sampler.clone())]));
        }
        Some(Pass { renderer: self, _guard: guard })
    }

    fn upload<T: Copy>(&self, buffer: &ID3D11Buffer, value: &T, capacity: usize) -> bool {
        let size = size_of::<T>();
        if size > capacity {
            return false;
        }
        let ctx = self.0.device.context();
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: buffer dinámico con escritura de CPU; `Map` da al menos
        // `capacity` bytes escribibles hasta `Unmap`.
        unsafe {
            if ctx.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_err() || mapped.pData.is_null() {
                return false;
            }
            std::ptr::copy_nonoverlapping((value as *const T).cast::<u8>(), mapped.pData.cast::<u8>(), size);
            ctx.Unmap(buffer, 0);
        }
        true
    }

    /// Reduce `src` en bloques de n×n sobre `dst` (`params` = n, ancho, alto, 0).
    pub fn reduce(&self, src: &Texture, dst: &Texture, params: [f32; 4]) -> bool {
        let Some(pass) = self.pass(dst, None, false) else { return false };
        if !self.upload(&self.0.params, &params, 16) {
            return false;
        }
        let ctx = self.0.device.context();
        // SAFETY: shaders, buffer y vistas válidos; secuencia serializada por el pase.
        unsafe {
            ctx.VSSetShader(&self.0.box_vs, None);
            ctx.PSSetShader(&self.0.box_ps, None);
            ctx.PSSetConstantBuffers(1, Some(&[Some(self.0.params.clone())]));
            ctx.PSSetShaderResources(0, Some(std::slice::from_ref(&src.0.srv)));
            ctx.Draw(3, 0);
            ctx.PSSetShaderResources(0, Some(&[None]));
        }
        drop(pass);
        true
    }

    /// Envía lo encolado a la GPU y devuelve una espera para saber cuándo termina.
    pub fn submit(&self) -> Pending {
        let device = &self.0.device;
        let desc = D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 };
        let mut query = None;
        // SAFETY: descripción local y salida local; el contexto está protegido.
        unsafe {
            let _ = device.raw().CreateQuery(&desc, Some(&mut query));
            if let Some(query) = &query {
                device.context().End(query);
            }
            device.context().Flush();
        }
        Pending { device: device.clone(), query }
    }
}

/// Un pase de render en curso.
pub struct Pass<'a> {
    renderer: &'a Renderer,
    _guard: ReentrantMutexGuard<'a, ()>,
}

impl Pass<'_> {
    /// Dibuja una capa (6 vértices que genera el shader) con sus uniformes y
    /// hasta tres texturas (plano principal, croma y máscara).
    pub fn draw<T: Copy>(&self, uniforms: &T, textures: [Option<&Texture>; 3]) {
        let r = &self.renderer.0;
        if !self.renderer.upload(&r.uniforms, uniforms, 256) {
            return;
        }
        let views = textures.map(|t| t.and_then(|t| t.0.srv.clone()));
        let ctx = r.device.context();
        // SAFETY: shaders, buffer y vistas válidos; secuencia serializada por el pase.
        unsafe {
            ctx.VSSetShader(&r.layer_vs, None);
            ctx.PSSetShader(&r.layer_ps, None);
            ctx.VSSetConstantBuffers(0, Some(&[Some(r.uniforms.clone())]));
            ctx.PSSetConstantBuffers(0, Some(&[Some(r.uniforms.clone())]));
            ctx.PSSetShaderResources(0, Some(&views));
            ctx.Draw(6, 0);
        }
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        let ctx = self.renderer.0.device.context();
        // SAFETY: suelta los destinos y texturas del pase (para que se puedan
        // leer o volver a usar como destino sin avisos del runtime).
        unsafe {
            ctx.PSSetShaderResources(0, Some(&[None, None, None]));
            ctx.OMSetRenderTargets(None, None);
        }
    }
}

/// Trabajo enviado a la GPU, pendiente de terminar.
pub struct Pending {
    device: Device,
    query: Option<ID3D11Query>,
}

// SAFETY: ver `Device`.
unsafe impl Send for Pending {}

impl Pending {
    /// Espera a que la GPU termine. `false` si el dispositivo se ha perdido.
    pub fn wait(self) -> bool {
        let Some(query) = self.query else { return !self.device.is_lost() };
        let start = std::time::Instant::now();
        loop {
            let mut done = BOOL(0);
            // SAFETY: consulta de evento válida; la salida es un BOOL local de su tamaño.
            let ok = unsafe {
                self.device.context().GetData(&query, Some((&raw mut done).cast()), size_of::<BOOL>() as u32, 0)
            };
            if ok.is_err() || self.device.is_lost() {
                return false;
            }
            if done.as_bool() {
                return true;
            }
            if start.elapsed() > std::time::Duration::from_secs(2) {
                return false;
            }
            std::thread::yield_now();
        }
    }
}
