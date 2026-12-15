//! Máscara de la persona (quitar el fondo).
//!
//! En macOS la daba Vision en el Neural Engine. En Windows la calcula Robust
//! Video Matting (MobileNetV3, GPL-3.0) con ONNX Runtime en la GPU (DirectML,
//! o en la CPU si no hay DirectX 12). Es un modelo recurrente: cada frame
//! recibe el estado del anterior, así que los bordes no parpadean.
//!
//! Por frame: el procesador de vídeo de la GPU reduce el frame a BGRA del
//! tamaño de entrada del modelo (unos cientos de KB que se leen a memoria), el
//! modelo da el alfa (0..1) y se devuelve como máscara R8 de ese tamaño. El
//! estado recurrente no sale de la GPU.
//!
//! DirectML sólo va rápido con formas fijas: el modelo está preparado
//! (`scripts/convert-rvm.py`) con `downsample_ratio` constante y cada
//! dimensión con nombre propio, y la sesión se abre para el tamaño de entrada
//! concreto (se rehace si cambia el del frame). Con formas dinámicas tardaba
//! casi el triple, casi todo en la CPU.

use crate::cv::{BufferPool, ColorMatrix, PixelBuffer, kCVPixelFormatType_32BGRA, kCVPixelFormatType_OneComponent8};
use ort::memory::{AllocationDevice, AllocatorType, MemoryInfo, MemoryType};
use ort::session::{IoBinding, Session};
use ort::value::Tensor;
use std::cell::RefCell;
use std::sync::OnceLock;

/// El modelo va dentro del ejecutable (15 MB): no hay archivos que perder.
static MODEL: &[u8] = include_bytes!("../../../resources/models/rvm_mobilenetv3_r050.onnx");

/// `downsample_ratio` fijado en el modelo: la red trabaja a la mitad y el
/// refinador devuelve el alfa al tamaño de entrada.
const RATIO: f64 = 0.5;
/// Ancho de la entrada del modelo en cada calidad.
const FAST_WIDTH: u32 = 512;
const BALANCED_WIDTH: u32 = 768;
/// Estado recurrente: nombre, canales y paso respecto a la imagen reducida.
const RECURRENT: [(&str, i64, f64); 4] = [("r1", 16, 2.0), ("r2", 20, 4.0), ("r3", 40, 8.0), ("r4", 64, 16.0)];

fn environment() -> Option<&'static ort::environment::Environment> {
    static ENV: OnceLock<Option<ort::environment::Environment>> = OnceLock::new();
    ENV.get_or_init(|| match ort::init().with_name("signalframe").build() {
        Ok(env) => Some(env),
        Err(e) => {
            log::warn!("Quitar el fondo: no se pudo iniciar ONNX Runtime: {e}");
            None
        }
    })
    .as_ref()
}

/// Forma (NCHW) de cada estado recurrente para una entrada de `(w, h)`.
fn recurrent_shapes((w, h): (u32, u32)) -> [(&'static str, [i64; 4]); 4] {
    let (dw, dh) = ((f64::from(w) * RATIO).round(), (f64::from(h) * RATIO).round());
    RECURRENT.map(|(name, channels, stride)| {
        (name, [1, channels, (dh / stride).ceil() as i64, (dw / stride).ceil() as i64])
    })
}

/// Sesión del modelo para una entrada de `size`: DirectML en la GPU; si no,
/// la CPU. Devuelve también si va en la GPU.
fn open_session(size: (u32, u32)) -> Result<(Session, bool), String> {
    let env = environment().ok_or("ONNX Runtime no está disponible")?;
    let text = |e: &dyn std::fmt::Display| e.to_string();
    let fixed = |builder: ort::session::builder::SessionBuilder| {
        let mut builder = builder
            .with_dimension_override("src_h", i64::from(size.1))
            .and_then(|b| b.with_dimension_override("src_w", i64::from(size.0)))?;
        for (name, [_, c, h, w]) in recurrent_shapes(size) {
            builder = builder
                .with_dimension_override(format!("{name}_c"), c)
                .and_then(|b| b.with_dimension_override(format!("{name}_h"), h))
                .and_then(|b| b.with_dimension_override(format!("{name}_w"), w))?;
        }
        Ok::<_, ort::Error<ort::session::builder::SessionBuilder>>(builder)
    };
    let gpu = || -> Result<Session, String> {
        // DirectML: ejecución secuencial y sin patrón de memoria (lo que pide
        // su EP), y un solo hilo de CPU que duerme en vez de esperar girando.
        let mut builder = Session::builder(env)
            .map_err(|e| text(&e))?
            .with_parallel_execution(false)
            .and_then(|b| b.with_memory_pattern(false))
            .and_then(|b| b.with_intra_threads(1))
            .and_then(|b| b.with_intra_op_spinning(false))
            .and_then(|b| b.with_inter_op_spinning(false))
            .and_then(fixed)
            .and_then(|b| b.with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()]))
            .map_err(|e| text(&e))?;
        builder.commit_from_memory(MODEL).map_err(|e| text(&e))
    };
    match gpu() {
        Ok(session) => {
            log::info!("Quitar el fondo: Robust Video Matting en la GPU (DirectML), entrada {}×{}", size.0, size.1);
            Ok((session, true))
        }
        Err(e) => {
            log::warn!("Quitar el fondo: sin DirectML ({e}); se usa la CPU");
            let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4));
            let mut builder = Session::builder(env)
                .map_err(|e| text(&e))?
                .with_intra_threads(threads)
                .and_then(|b| b.with_intra_op_spinning(false))
                .and_then(fixed)
                .map_err(|e| text(&e))?;
            builder.commit_from_memory(MODEL).map(|s| (s, false)).map_err(|e| text(&e))
        }
    }
}

/// Sesión, enlaces y escalado para un tamaño de frame.
struct State {
    session: Session,
    /// Entradas y salidas enlazadas; el estado recurrente va de `r*o` a `r*i`
    /// sin salir de la memoria del proveedor.
    binding: IoBinding,
    /// Tamaño de la entrada del modelo y del frame del que sale.
    input: (u32, u32),
    frame: (u32, u32),
    scaler: Option<(crate::gfx::Scaler, BufferPool)>,
}

impl State {
    fn open(frame: (u32, u32), width: u32) -> Result<Self, String> {
        let text = |e: ort::Error| e.to_string();
        let input = input_size(width, frame);
        let (session, gpu) = open_session(input)?;
        let mut binding = session.create_binding().map_err(text)?;
        // Primer frame: estado a cero.
        for (name, shape) in recurrent_shapes(input) {
            let len = shape.iter().product::<i64>() as usize;
            let zero = Tensor::from_array((shape.map(|d| d as usize), vec![0f32; len])).map_err(text)?;
            binding.bind_input(format!("{name}i"), &zero).map_err(text)?;
        }
        let device = if gpu {
            MemoryInfo::new(AllocationDevice::DIRECTML, 0, AllocatorType::Device, MemoryType::Default).map_err(text)?
        } else {
            MemoryInfo::default()
        };
        for (name, _) in recurrent_shapes(input) {
            binding.bind_output_to_device(format!("{name}o"), &device).map_err(text)?;
        }
        binding.bind_output_to_device("pha", &MemoryInfo::default()).map_err(text)?;
        Ok(Self { session, binding, input, frame, scaler: None })
    }
}

/// Segmentador de personas para una secuencia de frames (un solo hilo).
pub struct PersonSegmenter {
    fast: bool,
    state: RefCell<Option<State>>,
    /// Error al abrir la sesión: no se reintenta con cada frame.
    failed: RefCell<Option<String>>,
    /// Luma (0-255) del último frame en la rejilla de la máscara.
    luma: RefCell<Option<Vec<u8>>>,
}

impl PersonSegmenter {
    /// `fast`: calidad «rápida» (la mitad de gasto) en vez de «equilibrada».
    pub fn new(fast: bool) -> Self {
        Self { fast, state: RefCell::new(None), failed: RefCell::new(None), luma: RefCell::new(None) }
    }

    /// Luma del último frame segmentado a la resolución de su máscara (sale
    /// gratis de la imagen que ve el modelo; leerla del frame entero cuesta
    /// copiarlo a memoria).
    pub fn take_luma(&self) -> Option<Vec<u8>> {
        self.luma.borrow_mut().take()
    }

    /// Máscara (un componente de 8 bits) de la persona en `frame`.
    pub fn segment(&self, frame: &PixelBuffer) -> Result<Option<PixelBuffer>, String> {
        if let Some(error) = self.failed.borrow().as_ref() {
            return Err(error.clone());
        }
        let frame_size = (frame.width() as u32, frame.height() as u32);
        if frame_size.0 == 0 || frame_size.1 == 0 {
            return Ok(None);
        }
        let mut state = self.state.borrow_mut();
        if state.as_ref().is_none_or(|s| s.frame != frame_size) {
            *state = None;
            let width = if self.fast { FAST_WIDTH } else { BALANCED_WIDTH };
            match State::open(frame_size, width) {
                Ok(opened) => *state = Some(opened),
                Err(e) => {
                    *self.failed.borrow_mut() = Some(e.clone());
                    return Err(e);
                }
            }
        }
        let state = state.as_mut().expect("sesión abierta");
        let (w, h) = state.input;
        let rgb = small_rgb(state, frame).ok_or("no se pudo reducir el frame")?;
        let n = (w * h) as usize;
        let luma = (0..n).map(|i| (rgb[i] * 77.0 + rgb[n + i] * 150.0 + rgb[2 * n + i] * 29.0).round() as u8).collect();
        *self.luma.borrow_mut() = Some(luma);
        let text = |e: ort::Error| e.to_string();
        let src = Tensor::from_array(([1usize, 3, h as usize, w as usize], rgb)).map_err(text)?;
        state.binding.bind_input("src", &src).map_err(text)?;
        let mut outputs = state.session.run_binding(&state.binding).map_err(text)?;
        let alpha = {
            let pha = outputs.get("pha").ok_or("el modelo no dio el alfa")?;
            let (_, values) = pha.try_extract_tensor::<f32>().map_err(text)?;
            values.iter().map(|&a| (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect::<Vec<u8>>()
        };
        let next = RECURRENT.map(|(name, ..)| outputs.remove(format!("{name}o")));
        drop(outputs);
        for ((name, ..), value) in RECURRENT.into_iter().zip(next) {
            let value = value.ok_or("el modelo no dio su estado")?;
            state.binding.bind_input(format!("{name}i"), &value).map_err(text)?;
        }
        if alpha.len() != (w * h) as usize {
            return Err(format!("alfa de {} valores para {w}×{h}", alpha.len()));
        }
        Ok(PixelBuffer::from_bytes(w as usize, h as usize, kCVPixelFormatType_OneComponent8, ColorMatrix::Bt709, alpha))
    }
}

/// Entrada del modelo: `width` de ancho (o el del frame si es menor) con la
/// proporción del frame, en múltiplos de 16.
fn input_size(width: u32, (fw, fh): (u32, u32)) -> (u32, u32) {
    let round16 = |v: f64| ((v / 16.0).round() as u32).max(1) * 16;
    let w = round16(f64::from(width.min(fw)));
    let h = round16(f64::from(w) * f64::from(fh) / f64::from(fw));
    (w, h.min(2048))
}

/// El frame a `state.input` como RGB planar (NCHW) en 0..1: reducido en la GPU
/// y, si eso falla, muestreado en la CPU.
fn small_rgb(state: &mut State, frame: &PixelBuffer) -> Option<Vec<f32>> {
    let (w, h) = state.input;
    let n = (w * h) as usize;
    let mut out = vec![0f32; n * 3];
    if let Some(small) = scale_on_gpu(state, frame)
        && let Some(lock) = small.lock_read()
        && let Some(plane) = lock.plane(0)
    {
        for y in 0..h as usize {
            let row = plane.row(y, w as usize * 4);
            for (x, px) in row.chunks_exact(4).enumerate() {
                let i = y * w as usize + x;
                out[i] = f32::from(px[2]) / 255.0;
                out[n + i] = f32::from(px[1]) / 255.0;
                out[2 * n + i] = f32::from(px[0]) / 255.0;
            }
        }
        return Some(out);
    }
    let (fw, fh, rgba) = crate::ci::to_rgba(frame)?;
    for y in 0..h {
        let sy = ((y * fh) / h).min(fh - 1);
        for x in 0..w {
            let sx = ((x * fw) / w).min(fw - 1);
            let p = &rgba[((sy * fw + sx) * 4) as usize..][..3];
            let i = (y * w + x) as usize;
            out[i] = f32::from(p[0]) / 255.0;
            out[n + i] = f32::from(p[1]) / 255.0;
            out[2 * n + i] = f32::from(p[2]) / 255.0;
        }
    }
    Some(out)
}

/// Reduce (y pasa a BGRA) el frame con el procesador de vídeo de la GPU.
fn scale_on_gpu(state: &mut State, frame: &PixelBuffer) -> Option<PixelBuffer> {
    let (device, source) = frame.d3d()?;
    if state.scaler.is_none() {
        let scaler = crate::gfx::Scaler::new(device, state.frame, state.input)?;
        let pool = BufferPool::new(state.input.0, state.input.1, kCVPixelFormatType_32BGRA, ColorMatrix::Bt709)?;
        state.scaler = Some((scaler, pool));
    }
    let (scaler, pool) = state.scaler.as_ref()?;
    let out = pool.next()?;
    let (_, target) = out.d3d()?;
    scaler.run(source, target).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_keeps_the_frame_aspect_in_multiples_of_16() {
        assert_eq!(input_size(512, (1920, 1080)), (512, 288));
        assert_eq!(input_size(768, (1280, 720)), (768, 432));
        assert_eq!(input_size(768, (1080, 1920)), (768, 1360));
        assert_eq!(input_size(768, (320, 240)), (320, 240));
    }

    #[test]
    fn recurrent_state_follows_the_encoder_strides() {
        let shapes = recurrent_shapes((768, 432));
        assert_eq!(shapes[0], ("r1", [1, 16, 108, 192]));
        assert_eq!(shapes[3], ("r4", [1, 64, 14, 24]));
    }

    /// El modelo abre en la GPU, da un alfa del tamaño de entrada y su estado
    /// recurrente vale para el frame siguiente.
    #[test]
    #[ignore = "carga el modelo en la GPU"]
    fn runs_frame_after_frame() {
        let (w, h) = (1280usize, 720usize);
        let bgra = (0..w * h).flat_map(|i| [(i % 251) as u8, (i % 241) as u8, (i % 239) as u8, 255]).collect();
        let frame = PixelBuffer::from_bytes(w, h, kCVPixelFormatType_32BGRA, ColorMatrix::Bt709, bgra).unwrap();
        for fast in [false, true] {
            let segmenter = PersonSegmenter::new(fast);
            let start = std::time::Instant::now();
            for _ in 0..10 {
                let mask = segmenter.segment(&frame).unwrap().expect("máscara");
                assert_eq!((mask.width(), mask.height()), if fast { (512, 288) } else { (768, 432) });
            }
            println!("fast={fast}: {:?} por frame (con la apertura)", start.elapsed() / 10);
        }
    }
}
