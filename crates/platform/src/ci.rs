//! Imágenes de archivo y PNG (lo que hacía CoreImage en la versión de macOS).

use crate::cg::CGImage;
use crate::cv::{PixelBuffer, kCVPixelFormatType_32BGRA, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange};

/// Imagen de un archivo (PNG, JPEG, WebP, BMP, GIF, TIFF…).
pub fn load(path: &str) -> Option<CGImage> {
    crate::cg::load_image(path)
}

/// Un frame (NV12, BGRA o R8) como RGBA sin premultiplicar.
pub fn to_rgba(frame: &PixelBuffer) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h) = (frame.width(), frame.height());
    let lock = frame.lock_read()?;
    let mut rgba = vec![0u8; w * h * 4];
    let format = frame.pixel_format();
    if format == kCVPixelFormatType_32BGRA {
        let plane = lock.plane(0)?;
        for y in 0..h {
            let row = plane.row(y, w * 4);
            for x in 0..w.min(row.len() / 4) {
                let [b, g, r, a] = [row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]];
                let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&[un(r), un(g), un(b), a]);
            }
        }
    } else if frame.is_planar() {
        let (luma, chroma) = (lock.plane(0)?, lock.plane(1)?);
        let video = format == kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange;
        let bt601 = frame.is_bt601();
        for y in 0..h {
            for x in 0..w {
                let yv = luma.data[y * luma.stride + x] as f32;
                let c = (y / 2) * chroma.stride + (x / 2) * 2;
                let (cb, cr) = (chroma.data[c] as f32, chroma.data[c + 1] as f32);
                let (yv, cb, cr) = if video {
                    ((yv - 16.0) * 255.0 / 219.0, (cb - 128.0) * 255.0 / 224.0, (cr - 128.0) * 255.0 / 224.0)
                } else {
                    (yv, cb - 128.0, cr - 128.0)
                };
                let (r, g, b) = if bt601 {
                    (yv + 1.402 * cr, yv - 0.3441 * cb - 0.7141 * cr, yv + 1.772 * cb)
                } else {
                    (yv + 1.5748 * cr, yv - 0.1873 * cb - 0.4681 * cr, yv + 1.8556 * cb)
                };
                let px = |v: f32| v.round().clamp(0.0, 255.0) as u8;
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&[px(r), px(g), px(b), 255]);
            }
        }
    } else {
        let plane = lock.plane(0)?;
        for y in 0..h {
            for x in 0..w {
                let v = plane.data[y * plane.stride + x];
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
            }
        }
    }
    Some((w as u32, h as u32, rgba))
}

/// Un frame como BGRA opaco o sin premultiplicar (lo que pinta la interfaz).
pub fn to_bgra(frame: &PixelBuffer) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h, mut data) = to_rgba(frame)?;
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some((w, h, data))
}

/// Guarda un frame (NV12, BGRA o R8) como PNG.
pub fn write_png(frame: &PixelBuffer, path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("ruta vacía".into());
    }
    let (w, h, rgba) = to_rgba(frame).ok_or("no se pudo leer el frame")?;
    image::save_buffer(path, &rgba, w, h, image::ColorType::Rgba8).map_err(|e| e.to_string())
}
