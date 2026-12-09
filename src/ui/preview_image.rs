//! Preview del lienzo en la interfaz.
//!
//! En macOS el compositor entregaba una IOSurface que GPUI pintaba sin copias
//! (`paint_surface`). En Windows GPUI aún no puede pintar una textura
//! compartida de Direct3D 11: el frame del preview (ya reducido al tamaño en
//! pantalla) se copia a una imagen BGRA que GPUI sube a su atlas. Se convierte
//! una vez por frame nuevo y la imagen anterior se suelta del atlas.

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
    let (w, h, data) = ::platform::ci::to_bgra(frame)?;
    let buffer = image::RgbaImage::from_raw(w, h, data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Pinta `frame` en `bounds`.
pub fn paint(window: &mut Window, bounds: Bounds<Pixels>, canvas: Canvas, frame: &PixelBuffer) {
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
