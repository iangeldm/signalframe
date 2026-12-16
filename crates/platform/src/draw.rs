//! Dibujo 2D en memoria (el CoreGraphics de la versión de macOS) con Direct2D
//! sobre mapas de bits de WIC, decodificación de imágenes y pantallas.
//!
//! Las coordenadas son las de CoreGraphics: origen abajo a la izquierda y la y
//! hacia arriba. `DrawContext` las convierte a las de Direct2D (origen arriba).

use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::BOOL;

/// Rojo, verde y azul (de 0 a 1) de un color 0xRRGGBB.
#[inline]
pub fn rgb_components(rgb: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| ((rgb >> shift) & 0xFF) as f64 / 255.0)
}

// ---------- Geometría ----------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawPoint {
    pub x: f64,
    pub y: f64,
}

impl DrawPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawSize {
    pub width: f64,
    pub height: f64,
}

impl DrawSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawRect {
    pub origin: DrawPoint,
    pub size: DrawSize,
}

impl DrawRect {
    pub const fn new(origin: DrawPoint, size: DrawSize) -> Self {
        Self { origin, size }
    }

    /// El rectángulo con ancho y alto positivos (y cero si no es finito).
    fn normalized(self) -> Self {
        let finite = [self.origin.x, self.origin.y, self.size.width, self.size.height].iter().all(|v| v.is_finite());
        if !finite {
            return Self::default();
        }
        Self::new(
            DrawPoint::new(self.origin.x + self.size.width.min(0.0), self.origin.y + self.size.height.min(0.0)),
            DrawSize::new(self.size.width.abs(), self.size.height.abs()),
        )
    }
}

/// Transformación afín (giro de los vídeos).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Affine {
    pub const IDENTITY: Self = Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };
}

// ---------- Fábricas ----------

pub(crate) struct Factories {
    pub(crate) d2d: ID2D1Factory1,
    pub(crate) wic: IWICImagingFactory,
}

// SAFETY: la fábrica de Direct2D se crea multihilo y la de WIC es libre de
// hilos (CLSID_WICImagingFactory); ambas se pueden usar desde cualquier hilo.
unsafe impl Send for Factories {}
// SAFETY: ver `Send`.
unsafe impl Sync for Factories {}

pub(crate) fn factories() -> Option<&'static Factories> {
    static F: OnceLock<Option<Factories>> = OnceLock::new();
    F.get_or_init(|| {
        crate::com::ensure();
        // SAFETY: creación de fábricas del sistema con opciones por defecto.
        unsafe {
            let d2d: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None).ok()?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            Some(Factories { d2d, wic })
        }
    })
    .as_ref()
}

// ---------- Imágenes ----------

struct ImageData {
    width: usize,
    height: usize,
    /// BGRA premultiplicado, filas de `width * 4` bytes.
    data: Vec<u8>,
}

/// Imagen BGRA premultiplicada en memoria (el `Picture` de la versión de macOS).
#[derive(Clone)]
pub struct Picture(Arc<ImageData>);

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}×{})", self.0.width, self.0.height)
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Picture {
    pub fn from_bgra(width: usize, height: usize, data: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && data.len() == width * height * 4).then(|| Self(Arc::new(ImageData { width, height, data })))
    }

    pub fn width(&self) -> usize {
        self.0.width
    }

    pub fn height(&self) -> usize {
        self.0.height
    }

    /// Los píxeles de la fila `y`, contando desde arriba.
    pub fn row(&self, y: usize) -> Option<&[u8]> {
        self.0.data.chunks_exact(self.0.width * 4).nth(y)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0.data
    }
}

fn decode_with(decoder: &IWICBitmapDecoder) -> Option<Picture> {
    let f = factories()?;
    // SAFETY: decodificador válido; la conversión escribe en un búfer local del
    // tamaño exacto (paso × alto).
    unsafe {
        let frame = decoder.GetFrame(0).ok()?;
        let converter = f.wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        converter.GetSize(&mut w, &mut h).ok()?;
        let (w, h) = (w as usize, h as usize);
        if w == 0 || h == 0 || w > 16384 || h > 16384 {
            return None;
        }
        let mut data = vec![0u8; w * h * 4];
        converter.CopyPixels(std::ptr::null(), (w * 4) as u32, &mut data).ok()?;
        Picture::from_bgra(w, h, data)
    }
}

/// Imagen a partir de los bytes de un archivo (PNG, JPEG, WebP, GIF, BMP…).
pub fn decode_image(bytes: &[u8]) -> Option<Picture> {
    if bytes.is_empty() {
        return None;
    }
    let f = factories()?;
    // SAFETY: el flujo lee `bytes`, que sigue vivo hasta acabar de decodificar.
    unsafe {
        let stream = f.wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = f.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        decode_with(&decoder)
    }
}

/// Imagen de un archivo.
pub fn load_image(path: &str) -> Option<Picture> {
    if path.is_empty() {
        return None;
    }
    let f = factories()?;
    let wide = crate::wide(path);
    // SAFETY: ruta terminada en nulo que vive durante la llamada.
    unsafe {
        let decoder = f
            .wic
            .CreateDecoderFromFilename(
                windows::core::PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        decode_with(&decoder)
    }
}

/// Tamaño de una imagen en disco sin decodificarla entera.
pub fn image_size(path: &str) -> Option<(usize, usize)> {
    let f = factories()?;
    let wide = crate::wide(path);
    // SAFETY: ruta terminada en nulo que vive durante la llamada; salidas locales.
    unsafe {
        let decoder = f
            .wic
            .CreateDecoderFromFilename(
                windows::core::PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        Some((w as usize, h as usize))
    }
}

// ---------- Contexto de dibujo ----------

fn color([r, g, b, a]: [f64; 4]) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32, g: g as f32, b: b as f32, a: a as f32 }
}

/// Superficie de dibujo de Direct2D sobre un mapa de bits de WIC.
struct Canvas {
    bitmap: IWICBitmap,
    target: ID2D1RenderTarget,
    width: usize,
    height: usize,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Option<Self> {
        let f = factories()?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        // SAFETY: tamaños comprobados por quien llama; propiedades locales.
        unsafe {
            let bitmap = f.wic.CreateBitmap(width as u32, height as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).ok()?;
            let target = f.d2d.CreateWicBitmapRenderTarget(&bitmap, &props).ok()?;
            // Sin ClearType (no hay fondo opaco): escala de grises, como CoreImage.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            Some(Self { bitmap, target, width, height })
        }
    }

    /// Termina de dibujar y devuelve los píxeles (BGRA premultiplicado).
    fn finish(self) -> Option<Vec<u8>> {
        // SAFETY: `EndDraw` empareja el `BeginDraw` de `new`; el bloqueo de WIC da
        // `stride × alto` bytes legibles mientras viva.
        unsafe {
            self.target.EndDraw(None, None).ok()?;
            let rect = WICRect { X: 0, Y: 0, Width: self.width as i32, Height: self.height as i32 };
            let lock = self.bitmap.Lock(&rect, WICBitmapLockRead.0 as u32).ok()?;
            let stride = lock.GetStride().ok()? as usize;
            let (mut size, mut ptr) = (0u32, std::ptr::null_mut());
            lock.GetDataPointer(&mut size, &mut ptr).ok()?;
            if ptr.is_null() {
                return None;
            }
            let src = std::slice::from_raw_parts(ptr.cast_const(), size as usize);
            let row = self.width * 4;
            let mut out = Vec::with_capacity(row * self.height);
            for y in 0..self.height {
                out.extend_from_slice(src.get(y * stride..y * stride + row)?);
            }
            Some(out)
        }
    }
}

/// Contexto de dibujo con las coordenadas de CoreGraphics (y hacia arriba).
pub struct DrawContext {
    canvas: Canvas,
    /// Imágenes y textos con sombra se dibujan aparte y se componen al final.
    shadow: Option<(Canvas, f64, f64)>,
}

impl DrawContext {
    fn target(&self) -> &ID2D1RenderTarget {
        match &self.shadow {
            Some((layer, ..)) => &layer.target,
            None => &self.canvas.target,
        }
    }

    /// Rectángulo de CoreGraphics en coordenadas de Direct2D.
    fn rect(&self, rect: DrawRect) -> D2D_RECT_F {
        let r = rect.normalized();
        let h = self.canvas.height as f64;
        D2D_RECT_F {
            left: r.origin.x as f32,
            top: (h - r.origin.y - r.size.height) as f32,
            right: (r.origin.x + r.size.width) as f32,
            bottom: (h - r.origin.y) as f32,
        }
    }

    pub fn width(&self) -> usize {
        self.canvas.width
    }

    pub fn height(&self) -> usize {
        self.canvas.height
    }

    /// Rellena un rectángulo redondeado (el radio se limita a media caja) de
    /// color sRGB `rgba` (sin premultiplicar).
    pub fn fill_rounded_rect(&self, rect: DrawRect, radius: f64, rgba: [f64; 4]) {
        let r = self.rect(rect);
        let max = ((r.right - r.left).min(r.bottom - r.top) / 2.0).max(0.0) as f64;
        let radius = if radius.is_finite() { radius.clamp(0.0, max) } else { 0.0 } as f32;
        // Los fondos van siempre al lienzo, debajo de lo que tenga sombra.
        let target = &self.canvas.target;
        // SAFETY: destino en dibujo (entre BeginDraw y EndDraw) y pincel local.
        unsafe {
            let Ok(brush) = target.CreateSolidColorBrush(&color(rgba), None) else { return };
            let shape = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
            target.FillRoundedRectangle(&shape, &brush);
        }
    }

    /// Dibuja `image` estirada en `rect`, recortada a un rectángulo redondeado
    /// de radio `radius` si es mayor que cero.
    pub fn draw_image(&self, image: &Picture, rect: DrawRect, radius: f64) {
        let target = self.target();
        let r = self.rect(rect);
        let (w, h) = (image.width(), image.height());
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        // SAFETY: los píxeles cubren `w × h × 4` bytes con paso `w × 4`; el
        // mapa de bits los copia durante la llamada.
        unsafe {
            let Ok(bitmap) = target.CreateBitmap(
                D2D_SIZE_U { width: w as u32, height: h as u32 },
                Some(image.bytes().as_ptr().cast()),
                (w * 4) as u32,
                &props,
            ) else {
                return;
            };
            if radius <= 0.0 {
                target.DrawBitmap(&bitmap, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                return;
            }
            let sx = (r.right - r.left) / w as f32;
            let sy = (r.bottom - r.top) / h as f32;
            let brush_props = D2D1_BITMAP_BRUSH_PROPERTIES {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            };
            let Ok(brush) = target.CreateBitmapBrush(&bitmap, Some(&brush_props), None) else { return };
            let transform = windows_numerics::Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: r.left, M32: r.top };
            brush.SetTransform(&transform);
            let max = ((r.right - r.left).min(r.bottom - r.top) / 2.0).max(0.0);
            let radius = (radius as f32).min(max);
            target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &brush);
        }
    }

    /// Dibuja la línea con su caja empezando en `origin` (abajo a la izquierda).
    pub fn draw_line(&self, line: &crate::text::Line, origin: DrawPoint) {
        let top = self.canvas.height as f64 - origin.y - line.height;
        line.draw(self.target(), origin.x as f32, top as f32);
    }

    /// A partir de aquí, imágenes y textos proyectan una sombra negra (opacidad
    /// 0,9) desenfocada `blur` px y desplazada `dy` px hacia abajo.
    pub fn set_shadow(&mut self, blur: f64, dy: f64) {
        if blur <= 0.0 || self.shadow.is_some() {
            return;
        }
        if let Some(layer) = Canvas::new(self.canvas.width, self.canvas.height) {
            self.shadow = Some((layer, blur, dy));
        }
    }

    /// Compone la capa con sombra (si la hay) y devuelve los píxeles.
    fn finish(self) -> Option<Vec<u8>> {
        let Some((layer, blur, dy)) = self.shadow else { return self.canvas.finish() };
        let (w, h) = (self.canvas.width, self.canvas.height);
        let content = layer.finish()?;
        let shadow = shadow_of(&content, w, h, blur, dy);
        let base = self.canvas.finish()?;
        let mut out = base;
        for (dst, (sh, c)) in out.as_chunks_mut::<4>().0.iter_mut().zip(shadow.as_chunks::<4>().0.iter().zip(content.chunks_exact(4))) {
            over(dst, sh);
            over(dst, c);
        }
        Some(out)
    }
}

/// `src` (premultiplicado) sobre `dst`.
fn over(dst: &mut [u8], src: &[u8]) {
    let a = src[3] as u32;
    if a == 0 {
        return;
    }
    for i in 0..4 {
        dst[i] = (src[i] as u32 + (dst[i] as u32 * (255 - a) + 127) / 255).min(255) as u8;
    }
}

/// Sombra negra (90 %) de la silueta de `content`: desenfoque gaussiano
/// aproximado con tres cajas, desplazada `dy` px hacia abajo.
fn shadow_of(content: &[u8], w: usize, h: usize, blur: f64, dy: f64) -> Vec<u8> {
    let mut alpha: Vec<f32> = content.as_chunks::<4>().0.iter().map(|p| p[3] as f32).collect();
    // Tres pasadas de caja ≈ gaussiana de sigma = blur / 2 (como CoreGraphics).
    let sigma = (blur / 2.0).max(0.5);
    let radius = (((12.0 * sigma * sigma / 3.0) + 1.0).sqrt() / 2.0).round().max(1.0) as usize;
    let mut tmp = vec![0f32; alpha.len()];
    for _ in 0..3 {
        box_blur(&alpha, &mut tmp, w, h, radius, true);
        box_blur(&tmp, &mut alpha, w, h, radius, false);
    }
    let shift = dy.round() as isize;
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let sy = y as isize - shift;
        if sy < 0 || sy >= h as isize {
            continue;
        }
        for x in 0..w {
            let a = (alpha[sy as usize * w + x] * 0.9).round().clamp(0.0, 255.0) as u8;
            out[(y * w + x) * 4 + 3] = a;
        }
    }
    out
}

fn box_blur(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool) {
    let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
    let at = |o: usize, i: usize| if horizontal { o * w + i } else { i * w + o };
    let norm = 1.0 / (2 * r + 1) as f32;
    for o in 0..outer {
        let mut sum = 0f32;
        for i in 0..=r.min(inner - 1) {
            sum += src[at(o, i)];
        }
        for i in 0..inner {
            dst[at(o, i)] = sum * norm;
            let add = i + r + 1;
            if add < inner {
                sum += src[at(o, add)];
            }
            if i >= r {
                sum -= src[at(o, i - r)];
            }
        }
    }
}

/// Imagen BGRA premultiplicada en sRGB, en memoria normal.
pub struct Bitmap {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl Bitmap {
    /// La imagen que dibuje `paint`, sobre fondo transparente.
    pub fn draw(width: usize, height: usize, paint: impl FnOnce(&mut DrawContext)) -> Option<Self> {
        if width == 0 || height == 0 || width > 16384 || height > 16384 {
            return None;
        }
        let mut ctx = DrawContext { canvas: Canvas::new(width, height)?, shadow: None };
        paint(&mut ctx);
        let data = ctx.finish()?;
        Some(Self { width, height, data })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Los píxeles de la fila `y`, contando desde arriba.
    pub fn row(&self, y: usize) -> Option<&[u8]> {
        self.data.chunks_exact(self.width * 4).nth(y)
    }

    pub fn into_image(self) -> Option<Picture> {
        Picture::from_bgra(self.width, self.height, self.data)
    }
}

/// Espacio de color sRGB (en Windows todo se dibuja en sRGB; se conserva por
/// compatibilidad con el código que lo pedía).
pub fn srgb() -> Option<()> {
    Some(())
}

// ---------- Pantallas ----------

/// Una pantalla conectada.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayInfo {
    pub id: u32,
    /// Nombre de dispositivo de GDI (`\\.\DISPLAY1`).
    pub device: String,
    /// Rectángulo en el escritorio virtual (px físicos).
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    pub(crate) handle: isize,
}

/// Pantallas activas, la principal primero.
pub fn displays() -> Vec<DisplayInfo> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` es el `Vec` de `displays`, vivo durante la enumeración.
        let list = unsafe { &mut *(data.0 as *mut Vec<DisplayInfo>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: estructura local con su tamaño indicado.
        if unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.as_bool() {
            let device = crate::from_wide(&info.szDevice);
            let r = info.monitorInfo.rcMonitor;
            let id = device
                .trim_start_matches(r"\\.\DISPLAY")
                .parse::<u32>()
                .unwrap_or(list.len() as u32 + 1);
            list.push(DisplayInfo {
                id,
                device,
                x: r.left,
                y: r.top,
                width: (r.right - r.left).max(0) as u32,
                height: (r.bottom - r.top).max(0) as u32,
                primary: info.monitorInfo.dwFlags & 1 != 0,
                handle: monitor.0 as isize,
            });
        }
        true.into()
    }
    let mut list: Vec<DisplayInfo> = Vec::new();
    // SAFETY: la retrollamada recibe el puntero a `list`, vivo durante la llamada.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut list as isize));
    }
    list.sort_by_key(|d| (!d.primary, d.id));
    list
}

/// Pantallas activas (sus identificadores), hasta 16.
pub fn active_displays() -> Vec<u32> {
    displays().into_iter().take(16).map(|d| d.id).collect()
}

/// Identificador persistente de una pantalla (vacío si no existe): la ruta del
/// monitor (`\\?\DISPLAY#GSM5B09#…#{e6f07b5f-…}`), que no cambia al reconectarlo
/// ni al reordenar las pantallas, y es la que guarda OBS (`monitor_id`). Si
/// Windows no la da, el nombre de GDI (`\\.\DISPLAY1`).
pub fn display_uuid(id: u32) -> String {
    let Some(display) = displays().into_iter().find(|d| d.id == id) else { return String::new() };
    monitors()
        .into_iter()
        .find(|m| m.gdi == display.device && !m.path.is_empty())
        .map_or(display.device, |m| m.path)
}

/// Nombre de cada pantalla («DELL U2723QE», «Pantalla integrada»…) por identificador.
pub fn display_names() -> std::collections::HashMap<u32, String> {
    let by_device: std::collections::HashMap<String, u32> = displays().into_iter().map(|d| (d.device, d.id)).collect();
    let mut names = std::collections::HashMap::new();
    for monitor in monitors() {
        if let Some(&id) = by_device.get(&monitor.gdi) {
            let name = if monitor.name.is_empty() { format!("Pantalla {id}") } else { monitor.name };
            names.insert(id, name);
        }
    }
    names
}

/// Monitor activo según la configuración de pantallas.
struct Monitor {
    /// Nombre de GDI de su origen (`\\.\DISPLAY1`).
    gdi: String,
    name: String,
    path: String,
}

fn monitors() -> Vec<Monitor> {
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    let mut out = Vec::new();
    let (mut paths_len, mut modes_len) = (0u32, 0u32);
    // SAFETY: primero se piden los tamaños y luego se rellenan vectores de ese
    // tamaño; las consultas de nombre usan estructuras locales con su cabecera.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths_len, &mut modes_len).is_err() {
            return out;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); paths_len as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_len as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths_len, paths.as_mut_ptr(), &mut modes_len, modes.as_mut_ptr(), None)
            .is_err()
        {
            return out;
        }
        for path in &paths[..paths_len as usize] {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapterId = path.sourceInfo.adapterId;
            source.header.id = path.sourceInfo.id;
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target.header.adapterId = path.targetInfo.adapterId;
            target.header.id = path.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 || DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                continue;
            }
            out.push(Monitor {
                gdi: crate::from_wide(&source.viewGdiDeviceName),
                name: crate::from_wide(&target.monitorFriendlyDeviceName),
                path: crate::from_wide(&target.monitorDevicePath),
            });
        }
    }
    out
}

/// La pantalla principal.
pub fn main_display() -> Option<u32> {
    displays().first().map(|d| d.id)
}

#[cfg(test)]
mod tests {
    /// Con pantallas reales: el uuid es la ruta del monitor y no se repite.
    #[test]
    #[ignore = "necesita pantallas reales"]
    fn display_uuids_are_monitor_paths() {
        let ids: Vec<u32> = super::displays().into_iter().map(|d| d.id).collect();
        let uuids: Vec<String> = ids.iter().map(|&id| super::display_uuid(id)).collect();
        println!("{:?}", ids.iter().zip(&uuids).collect::<Vec<_>>());
        assert!(!uuids.is_empty());
        for uuid in &uuids {
            assert!(uuid.starts_with(r"\\?\DISPLAY#"), "{uuid}");
        }
        let mut unique = uuids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), uuids.len());
    }
}
