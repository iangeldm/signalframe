//! Preview del lienzo en la interfaz.
//!
//! Como el `paint_surface` de macOS: el frame del preview (NV12, ya reducido al
//! tamaño en pantalla) es una textura compartida de Direct3D 11 que GPUI abre
//! en su dispositivo y pinta sin pasar por la CPU (`vendor/gpui-pre-windows`,
//! `shared_surfaces.rs`). GPUI retiene el frame mientras lo dibuja, así el
//! compositor no lo reutiliza antes de tiempo.
//!
//! Si no se puede (la interfaz va en otro adaptador, la textura no se pudo
//! compartir, o `SIGNALFRAME_PREVIEW_CPU=1`), el frame se copia a una imagen BGRA
//! que GPUI sube a su atlas: una conversión por frame nuevo, y la imagen
//! anterior se suelta del atlas.

use crate::config::Canvas;
use crate::engine::sys::PixelBuffer;
use gpui_kit::{Bounds, Corners, Pixels, RenderImage, Window};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    /// Último frame pintado de cada lienzo y su imagen en el atlas.
    static IMAGES: RefCell<HashMap<Canvas, (PixelBuffer, Arc<RenderImage>)>> = RefCell::new(HashMap::new());
}

fn image_of(frame: &PixelBuffer) -> Option<Arc<RenderImage>> {
    let (w, h, data) = ::platform::picture::to_bgra(frame)?;
    let buffer = image::RgbaImage::from_raw(w, h, data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Pinta `frame` en `bounds`.
pub fn paint(window: &mut Window, bounds: Bounds<Pixels>, canvas: Canvas, frame: &PixelBuffer) {
    if !cpu_only()
        && let Some(handle) = frame.shared_handle()
    {
        if let Some((_, old)) = IMAGES.with(|images| images.borrow_mut().remove(&canvas)) {
            let _ = window.drop_image(old);
        }
        let surface = gpui_kit::SharedSurface {
            id: frame.id(),
            handle,
            width: frame.width() as u32,
            height: frame.height() as u32,
            keep_alive: Arc::new(frame.clone()),
        };
        window.paint_surface(bounds, surface);
        return;
    }
    let image = IMAGES.with(|images| {
        let mut images = images.borrow_mut();
        if let Some((shown, image)) = images.get(&canvas)
            && shown == frame
        {
            return Some(image.clone());
        }
        let image = image_of(frame)?;
        if let Some((_, old)) = images.insert(canvas, (frame.clone(), image.clone())) {
            let _ = window.drop_image(old);
        }
        Some(image)
    });
    if let Some(image) = image {
        let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
    }
}

/// Pintar copiando a la CPU: forzado o porque GPUI no pudo abrir la textura.
fn cpu_only() -> bool {
    static FORCED: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("SIGNALFRAME_PREVIEW_CPU").is_some_and(|v| v == "1"));
    *FORCED || gpui_kit::SHARED_SURFACE_FAILED.load(std::sync::atomic::Ordering::Relaxed)
}
