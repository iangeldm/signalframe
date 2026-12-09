//! Buffers de imagen compartibles entre hilos (el `CVPixelBuffer` de la
//! versión de macOS), pools y acceso seguro a su memoria desde la CPU.
//!
//! Cada buffer es una textura de Direct3D 11 en la GPU (BGRA, NV12 o R8) del
//! dispositivo compartido (`gfx::Device::shared`): la captura, el compositor,
//! el codificador y el preview la usan sin copiarla.
//!
//! Lectura desde la CPU: `PixelBuffer::lock_read` copia la textura a memoria
//! (sólo para diagnósticos, pruebas y entradas pequeñas).
//!
//! Escritura desde la CPU: sólo sobre un `PixelBufferMut`, un buffer recién
//! sacado del pool del que no existe ninguna otra referencia. Al convertirlo en
//! `PixelBuffer` se sube a la GPU.

#![allow(non_upper_case_globals)]

use crate::gfx::{Device, Format, Texture};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    ID3D11Texture2D,
};

/// Formatos de píxel (los mismos códigos de cuatro letras que CoreVideo).
pub const kCVPixelFormatType_32BGRA: u32 = u32::from_be_bytes(*b"BGRA");
pub const kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange: u32 = u32::from_be_bytes(*b"420v");
pub const kCVPixelFormatType_420YpCbCr8BiPlanarFullRange: u32 = u32::from_be_bytes(*b"420f");
pub const kCVPixelFormatType_OneComponent8: u32 = u32::from_be_bytes(*b"L008");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMatrix {
    Bt601,
    Bt709,
}

/// Geometría de un plano en la copia de CPU (filas sin relleno).
#[derive(Clone, Copy)]
struct PlaneLayout {
    offset: usize,
    stride: usize,
    width: usize,
    height: usize,
}

fn is_nv12(format: u32) -> bool {
    format == kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange || format == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
}

fn bytes_per_pixel(format: u32) -> usize {
    if format == kCVPixelFormatType_32BGRA { 4 } else { 1 }
}

fn layouts(format: u32, width: usize, height: usize) -> ([PlaneLayout; 2], usize) {
    let stride = width * bytes_per_pixel(format);
    let first = PlaneLayout { offset: 0, stride, width, height };
    if is_nv12(format) {
        // Con tamaños impares el croma redondea hacia arriba (como CoreVideo).
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        let chroma = PlaneLayout { offset: stride * height, stride: cw * 2, width: cw, height: ch };
        ([first, chroma], stride * height + cw * 2 * ch)
    } else {
        ([first, first], stride * height)
    }
}

fn texture_format(format: u32) -> Option<Format> {
    match format {
        f if f == kCVPixelFormatType_32BGRA => Some(Format::Bgra),
        f if is_nv12(f) => Some(Format::Nv12),
        f if f == kCVPixelFormatType_OneComponent8 => Some(Format::R8),
        _ => None,
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Una imagen en la GPU (y, mientras se escribe desde la CPU, en memoria).
pub struct Surface {
    id: u64,
    width: usize,
    height: usize,
    format: u32,
    matrix: ColorMatrix,
    p3: bool,
    /// Textura en la GPU (se crea al publicar si el buffer nació en la CPU).
    gpu: OnceLock<Option<(Device, ID3D11Texture2D)>>,
    /// Vistas de los planos para los shaders.
    views: [OnceLock<Option<Texture>>; 2],
    /// Copia en memoria: autoritativa mientras no haya textura.
    cpu: Mutex<Option<Vec<u8>>>,
    /// La textura se creó compartible con otros dispositivos.
    shared: bool,
}

// SAFETY: la textura D3D11 es un objeto COM de un dispositivo libre de hilos y
// el resto del estado está protegido (OnceLock, Mutex).
unsafe impl Send for Surface {}
// SAFETY: ver `Send`.
unsafe impl Sync for Surface {}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Surface#{} {}×{} {:#x}", self.id, self.width, self.height, self.format)
    }
}

impl Surface {
    fn new(width: usize, height: usize, format: u32, matrix: ColorMatrix, gpu: bool, shared: bool) -> Option<Self> {
        if !(1..=crate::gfx::MAX_TEXTURE_SIZE).contains(&width) || !(1..=crate::gfx::MAX_TEXTURE_SIZE).contains(&height) {
            return None;
        }
        let tex_format = texture_format(format)?;
        let surface = Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            format,
            matrix,
            p3: false,
            gpu: OnceLock::new(),
            views: [OnceLock::new(), OnceLock::new()],
            cpu: Mutex::new(None),
            shared: false,
        };
        let mut surface = surface;
        if gpu && let Some(device) = Device::shared() {
            let texture = crate::gfx::create_texture_ex(&device, tex_format, width, height, true, shared)
                .map(|t| (t, shared))
                .or_else(|| crate::gfx::create_texture(&device, tex_format, width, height, true).map(|t| (t, false)));
            if let Some((texture, shared)) = texture {
                surface.shared = shared;
                let _ = surface.gpu.set(Some((device, texture)));
                return Some(surface);
            }
        }
        *surface.cpu.lock() = Some(vec![0; layouts(format, width, height).1]);
        Some(surface)
    }

    /// Textura de la GPU, subiendo la copia de memoria si aún no la tiene.
    fn gpu(&self) -> Option<&(Device, ID3D11Texture2D)> {
        self.gpu
            .get_or_init(|| {
                let device = Device::shared()?;
                let texture = crate::gfx::create_texture(&device, texture_format(self.format)?, self.width, self.height, true)?;
                let cpu = self.cpu.lock();
                if let Some(data) = cpu.as_ref() {
                    upload(&device, &texture, data, self.width * bytes_per_pixel(self.format));
                }
                Some((device, texture))
            })
            .as_ref()
    }
}

fn upload(device: &Device, texture: &ID3D11Texture2D, data: &[u8], stride: usize) {
    // SAFETY: `data` cubre la textura entera con filas de `stride` bytes (en
    // NV12, el plano de croma va justo después del de luma con el mismo paso,
    // que es lo que espera `UpdateSubresource` para formatos planares).
    unsafe {
        device.context().UpdateSubresource(texture, 0, None, data.as_ptr().cast(), stride as u32, data.len() as u32);
    }
}

/// Copia la textura a memoria con filas sin relleno.
fn readback(device: &Device, texture: &ID3D11Texture2D, format: u32, width: usize, height: usize) -> Option<Vec<u8>> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: textura válida; sólo lee su descripción.
    unsafe { texture.GetDesc(&mut desc) };
    desc.Usage = D3D11_USAGE_STAGING;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    desc.MiscFlags = 0;
    let mut staging = None;
    // SAFETY: descripción local derivada de una textura válida; salida local.
    unsafe { device.raw().CreateTexture2D(&desc, None, Some(&mut staging)) }.ok()?;
    let staging = staging?;
    let (planes, total) = layouts(format, width, height);
    let mut out = vec![0u8; total];
    let ctx = device.context();
    let _lock = device.lock();
    // SAFETY: copia entre recursos del mismo dispositivo y tamaño; `Map` da
    // `RowPitch` bytes por fila durante el mapeo (en NV12, el croma empieza
    // tras `height` filas de luma con el mismo paso).
    unsafe {
        ctx.CopyResource(&staging, texture);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).ok()?;
        let base = mapped.pData.cast::<u8>().cast_const();
        let pitch = mapped.RowPitch as usize;
        if !base.is_null() {
            let plane_count = if is_nv12(format) { 2 } else { 1 };
            for (index, plane) in planes.iter().take(plane_count).enumerate() {
                let src_start = if index == 0 { 0 } else { pitch * height };
                for y in 0..plane.height {
                    let src = std::slice::from_raw_parts(base.add(src_start + y * pitch), plane.stride);
                    out[plane.offset + y * plane.stride..][..plane.stride].copy_from_slice(src);
                }
            }
        }
        ctx.Unmap(&staging, 0);
    }
    Some(out)
}

/// Buffer de imagen con conteo de referencias, compartible entre hilos.
#[derive(Clone, Debug)]
pub struct PixelBuffer(pub Arc<Surface>);

impl PartialEq for PixelBuffer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for PixelBuffer {}

impl PixelBuffer {
    /// Envuelve una textura ya escrita por el sistema (captura, decodificador).
    pub(crate) fn from_texture(
        device: &Device,
        texture: ID3D11Texture2D,
        width: usize,
        height: usize,
        format: u32,
        matrix: ColorMatrix,
    ) -> Self {
        let surface = Surface {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            format,
            matrix,
            p3: false,
            gpu: OnceLock::new(),
            views: [OnceLock::new(), OnceLock::new()],
            cpu: Mutex::new(None),
            shared: false,
        };
        let _ = surface.gpu.set(Some((device.clone(), texture)));
        Self(Arc::new(surface))
    }

    /// Un buffer nuevo con estos píxeles (BGRA, NV12 o R8 con filas sin relleno).
    pub fn from_bytes(width: usize, height: usize, format: u32, matrix: ColorMatrix, data: Vec<u8>) -> Option<Self> {
        if data.len() != layouts(format, width, height).1 {
            return None;
        }
        let surface = Surface::new(width, height, format, matrix, false, false)?;
        *surface.cpu.lock() = Some(data);
        let buffer = Self(Arc::new(surface));
        let _ = buffer.0.gpu();
        Some(buffer)
    }

    pub fn width(&self) -> usize {
        self.0.width
    }

    pub fn height(&self) -> usize {
        self.0.height
    }

    pub fn pixel_format(&self) -> u32 {
        self.0.format
    }

    pub fn is_planar(&self) -> bool {
        is_nv12(self.0.format)
    }

    /// ¿Declara matriz BT.601? (Por defecto se asume BT.709.)
    pub fn is_bt601(&self) -> bool {
        self.0.matrix == ColorMatrix::Bt601
    }

    /// ¿Declara primarios Display P3?
    pub fn is_p3(&self) -> bool {
        self.0.p3
    }

    /// Identificador único del buffer (para cachés).
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Vista del plano `plane` para los shaders (0: BGRA, luma o R8; 1: croma).
    pub fn texture(&self, plane: usize) -> Option<Texture> {
        let slot = self.0.views.get(plane)?;
        slot.get_or_init(|| {
            let (device, texture) = self.0.gpu()?;
            let (format, w, h) = match (texture_format(self.0.format)?, plane) {
                (Format::Nv12, 0) => (Format::R8, self.0.width, self.0.height),
                (Format::Nv12, _) => (Format::Rg8, self.0.width / 2, self.0.height / 2),
                (format, 0) => (format, self.0.width, self.0.height),
                _ => return None,
            };
            Texture::view(device, texture, format, w, h, true)
                .or_else(|| Texture::view(device, texture, format, w, h, false))
        })
        .clone()
    }

    /// La textura completa (para el codificador o copias en la GPU).
    pub(crate) fn d3d(&self) -> Option<(&Device, &ID3D11Texture2D)> {
        self.0.gpu().map(|(d, t)| (d, t))
    }

    /// Handle para abrir la textura en otro dispositivo del mismo adaptador
    /// (`OpenSharedResource`); `None` si no se creó compartible. No se cierra.
    pub fn shared_handle(&self) -> Option<isize> {
        if !self.0.shared {
            return None;
        }
        let (_, texture) = self.0.gpu.get()?.as_ref()?;
        let resource: windows::Win32::Graphics::Dxgi::IDXGIResource = windows::core::Interface::cast(texture).ok()?;
        // SAFETY: recurso válido creado con `D3D11_RESOURCE_MISC_SHARED`.
        let handle = unsafe { resource.GetSharedHandle() }.ok()?;
        Some(handle.0 as isize)
    }

    /// Copia la imagen a memoria para leerla.
    pub fn lock_read(&self) -> Option<ReadLock<'_>> {
        let data = {
            let cpu = self.0.cpu.lock();
            match cpu.as_ref() {
                Some(data) if self.0.gpu.get().is_none_or(|g| g.is_none()) => Some(data.clone()),
                _ => None,
            }
        };
        let data = match data {
            Some(data) => data,
            None => {
                let (device, texture) = self.0.gpu()?;
                readback(device, texture, self.0.format, self.0.width, self.0.height)?
            }
        };
        Some(ReadLock { buffer: self, data })
    }
}

/// Plano de un buffer copiado: `data` cubre `stride * height` bytes.
pub struct Plane<'a> {
    pub data: &'a [u8],
    pub stride: usize,
    pub width: usize,
    pub height: usize,
}

impl Plane<'_> {
    /// Los primeros `len` bytes de la fila `y` (menos si no caben).
    pub fn row(&self, y: usize, len: usize) -> &[u8] {
        let start = y.saturating_mul(self.stride).min(self.data.len());
        let end = start.saturating_add(len.min(self.stride)).min(self.data.len());
        &self.data[start..end]
    }
}

/// Plano de un buffer para escribir: `data` cubre `stride * height` bytes.
pub struct PlaneMut<'a> {
    pub data: &'a mut [u8],
    pub stride: usize,
    pub width: usize,
    pub height: usize,
}

/// Copia en memoria de un buffer.
pub struct ReadLock<'a> {
    buffer: &'a PixelBuffer,
    data: Vec<u8>,
}

impl ReadLock<'_> {
    /// El plano `index` (0 en buffers no planares).
    pub fn plane(&self, index: usize) -> Option<Plane<'_>> {
        let surface = &self.buffer.0;
        if index > 0 && !is_nv12(surface.format) {
            return None;
        }
        let (planes, _) = layouts(surface.format, surface.width, surface.height);
        let p = planes.get(index)?;
        let data = self.data.get(p.offset..p.offset + p.stride * p.height)?;
        Some(Plane { data, stride: p.stride, width: p.width, height: p.height })
    }
}

/// Buffer recién creado del que no existe ninguna otra referencia: el único
/// que se puede escribir desde la CPU.
#[derive(Debug)]
pub struct PixelBufferMut(Arc<Surface>);

impl PixelBufferMut {
    pub fn width(&self) -> usize {
        self.0.width
    }

    pub fn height(&self) -> usize {
        self.0.height
    }

    /// Bloquea la memoria para escribirla.
    pub fn lock(&mut self) -> Option<WriteLock<'_>> {
        let mut cpu = self.0.cpu.lock();
        if cpu.is_none() {
            *cpu = Some(vec![0; layouts(self.0.format, self.0.width, self.0.height).1]);
        }
        Some(WriteLock { surface: &self.0, data: cpu })
    }

    /// Copia `image` (BGRA premultiplicado del mismo tamaño) en el buffer.
    pub fn draw_image(&mut self, image: &crate::cg::CGImage) -> bool {
        if self.0.format != kCVPixelFormatType_32BGRA || (image.width(), image.height()) != (self.width(), self.height()) {
            return false;
        }
        let Some(mut lock) = self.lock() else { return false };
        let Some(plane) = lock.plane_mut(0) else { return false };
        let row = plane.width * 4;
        for y in 0..plane.height {
            let Some(src) = image.row(y) else { return false };
            plane.data[y * plane.stride..][..row].copy_from_slice(&src[..row]);
        }
        true
    }

    /// El buffer, ya escrito, para publicarlo (se sube a la GPU).
    pub fn into_shared(self) -> PixelBuffer {
        let surface = self.0;
        if let Some(Some((device, texture))) = surface.gpu.get() {
            let data = surface.cpu.lock().take();
            if let Some(data) = data {
                upload(device, texture, &data, surface.width * bytes_per_pixel(surface.format));
            }
        } else {
            // Sin textura aún: se crea con los datos de la CPU.
            let _ = surface.gpu();
            if surface.gpu.get().is_some_and(|g| g.is_some()) {
                surface.cpu.lock().take();
            }
        }
        PixelBuffer(surface)
    }
}

/// Memoria de un `PixelBufferMut` para escribirla.
pub struct WriteLock<'a> {
    surface: &'a Surface,
    data: parking_lot::MutexGuard<'a, Option<Vec<u8>>>,
}

impl WriteLock<'_> {
    /// El plano `index` (0 en buffers no planares).
    pub fn plane_mut(&mut self, index: usize) -> Option<PlaneMut<'_>> {
        let s = self.surface;
        if index > 0 && !is_nv12(s.format) {
            return None;
        }
        let (planes, _) = layouts(s.format, s.width, s.height);
        let p = *planes.get(index)?;
        let data = self.data.as_mut()?.get_mut(p.offset..p.offset + p.stride * p.height)?;
        Some(PlaneMut { data, stride: p.stride, width: p.width, height: p.height })
    }
}

/// Pool de buffers en la GPU que se reutilizan cuando nadie los usa.
pub struct BufferPool {
    surfaces: Mutex<Vec<Arc<Surface>>>,
    pub width: u32,
    pub height: u32,
    format: u32,
    matrix: ColorMatrix,
    shared: bool,
}

impl BufferPool {
    pub fn new(width: u32, height: u32, pixel_format: u32, matrix: ColorMatrix) -> Option<Self> {
        if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
            return None;
        }
        texture_format(pixel_format)?;
        Some(Self { surfaces: Mutex::new(Vec::new()), width, height, format: pixel_format, matrix, shared: false })
    }

    /// Como `new`, con texturas que la interfaz puede abrir en su dispositivo
    /// (`PixelBuffer::shared_handle`) para pintarlas sin copiarlas a la CPU.
    pub fn new_shared(width: u32, height: u32, pixel_format: u32, matrix: ColorMatrix) -> Option<Self> {
        Some(Self { shared: true, ..Self::new(width, height, pixel_format, matrix)? })
    }

    /// Suelta los buffers que nadie usa.
    pub fn release_unused(&self) {
        self.surfaces.lock().retain(|s| Arc::strong_count(s) > 1);
    }

    fn take(&self, gpu: bool) -> Option<Arc<Surface>> {
        let mut surfaces = self.surfaces.lock();
        if let Some(free) = surfaces.iter().find(|s| Arc::strong_count(s) == 1) {
            return Some(free.clone());
        }
        let surface = Arc::new(Surface::new(self.width as usize, self.height as usize, self.format, self.matrix, gpu, self.shared)?);
        surfaces.push(surface.clone());
        Some(surface)
    }

    /// Un buffer para la GPU (o para leerlo); ver `next_mut` para escribirlo desde la CPU.
    pub fn next(&self) -> Option<PixelBuffer> {
        self.take(true).map(PixelBuffer)
    }

    /// Un buffer único para escribirlo desde la CPU antes de publicarlo.
    pub fn next_mut(&self) -> Option<PixelBufferMut> {
        self.take(true).map(PixelBufferMut)
    }
}
