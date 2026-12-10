//! Lectura de archivos de vídeo y audio (el `AVAssetReader` de la versión de
//! macOS) con el `IMFSourceReader` de Media Foundation.

use crate::cg::{CGAffineTransform, CGSize};
use crate::cm::{CMSampleBuffer, CMTime};
use crate::cv::{ColorMatrix, PixelBuffer, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange};
use crate::mf_gpu::GpuFrames;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::PCWSTR;

const FIRST_VIDEO_STREAM: u32 = 0xFFFF_FFFC;
const FIRST_AUDIO_STREAM: u32 = 0xFFFF_FFFD;
const MEDIA_SOURCE: u32 = 0xFFFF_FFFF;

fn unpack(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
}

struct SendReader(IMFSourceReader);
// SAFETY: el lector de Media Foundation es libre de hilos y se usa con un Mutex.
unsafe impl Send for SendReader {}

/// Lector del archivo. Con `video_processing`, el vídeo sale en NV12: con
/// `gpu`, decodificado y convertido en la GPU (cada muestra trae una textura).
fn open_reader(path: &str, video_processing: bool, gpu: Option<&GpuFrames>) -> Option<IMFSourceReader> {
    if path.is_empty() || !crate::com::media_foundation() {
        return None;
    }
    let wide = crate::wide(path);
    // SAFETY: ruta terminada en nulo; atributos locales.
    unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 3).ok()?;
        let attrs = attrs?;
        if video_processing && !gpu.is_some_and(|gpu| gpu.configure(&attrs)) {
            let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
        }
        MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), &attrs).ok()
    }
}

/// Archivo audiovisual abierto.
pub struct Asset {
    path: String,
    reader: Mutex<Option<SendReader>>,
}

impl Asset {
    pub fn open(path: &str) -> Self {
        Self { path: path.to_string(), reader: Mutex::new(open_reader(path, false, None).map(SendReader)) }
    }

    /// Si el vídeo no se puede decodificar porque falta el códec, su nombre
    /// (HEVC, AV1, VP9… vienen de extensiones de Microsoft Store).
    pub fn missing_video_codec(&self) -> Option<String> {
        let native = self.stream_type(FIRST_VIDEO_STREAM)?;
        // SAFETY: tipo de medio válido; sólo lee atributos.
        let subtype = unsafe { native.GetGUID(&MF_MT_SUBTYPE).ok()? };
        let reader = open_reader(&self.path, true, None)?;
        // SAFETY: lector válido; tipo de medio local.
        let decodes = unsafe {
            let kind = MFCreateMediaType().ok()?;
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
            kind.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).ok()?;
            reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &kind).is_ok()
        };
        if decodes {
            return None;
        }
        Some(crate::mf_gpu::codec_name(&subtype).map_or_else(|| format!("{subtype:?}"), str::to_string))
    }

    /// Giro (grados en sentido horario) con el que hay que mostrar el vídeo.
    fn rotation(&self) -> u32 {
        self.stream_type(FIRST_VIDEO_STREAM)
            // SAFETY: tipo de medio válido; sólo lee un atributo.
            .and_then(|kind| unsafe { kind.GetUINT32(&MF_MT_VIDEO_ROTATION).ok() })
            .unwrap_or(0)
    }

    /// Duración en segundos (NaN si no se conoce).
    pub fn duration_secs(&self) -> f64 {
        let guard = self.reader.lock();
        let Some(reader) = guard.as_ref() else { return f64::NAN };
        // SAFETY: lector válido; la PROPVARIANT es local.
        unsafe {
            match reader.0.GetPresentationAttribute(MEDIA_SOURCE, &MF_PD_DURATION) {
                Ok(value) => propvariant_u64(&value).map_or(f64::NAN, |hns| hns as f64 / 1e7),
                Err(_) => f64::NAN,
            }
        }
    }

    fn stream_type(&self, stream: u32) -> Option<IMFMediaType> {
        let guard = self.reader.lock();
        // SAFETY: lector válido.
        unsafe { guard.as_ref()?.0.GetNativeMediaType(stream, 0).ok() }
    }

    pub fn has_audio(&self) -> bool {
        self.stream_type(FIRST_AUDIO_STREAM).is_some()
    }

    /// Tamaño natural y transformación (giro) de la primera pista de vídeo.
    pub fn video_geometry(&self) -> Option<(CGSize, CGAffineTransform)> {
        let kind = self.stream_type(FIRST_VIDEO_STREAM)?;
        // SAFETY: tipo de medio válido; sólo lee atributos.
        let (w, h, rotation) = unsafe {
            let (w, h) = unpack(kind.GetUINT64(&MF_MT_FRAME_SIZE).ok()?);
            (w, h, kind.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0))
        };
        let transform = match rotation {
            90 => CGAffineTransform { a: 0.0, b: 1.0, c: -1.0, d: 0.0, tx: h as f64, ty: 0.0 },
            180 => CGAffineTransform { a: -1.0, b: 0.0, c: 0.0, d: -1.0, tx: w as f64, ty: h as f64 },
            270 => CGAffineTransform { a: 0.0, b: -1.0, c: 1.0, d: 0.0, tx: 0.0, ty: w as f64 },
            _ => CGAffineTransform::IDENTITY,
        };
        Some((CGSize::new(w as f64, h as f64), transform))
    }

    /// Lector desde `start`, con imagen sólo si `with_video` y con el audio en
    /// PCM float32 intercalado a `audio_rate` con `channels` canales.
    pub fn reader(&self, start: Duration, with_video: bool, audio_rate: u32, channels: u32) -> Result<Reader, String> {
        if !(8_000..=384_000).contains(&audio_rate) || !(1..=32).contains(&channels) {
            return Err("Formato PCM fuera de rango".into());
        }
        let mut gpu = if with_video { GpuFrames::new() } else { None };
        let reader = match open_reader(&self.path, true, gpu.as_ref()) {
            Some(reader) => reader,
            None if gpu.is_some() => {
                gpu = None;
                open_reader(&self.path, true, None).ok_or("No se pudo abrir el archivo")?
            }
            None => return Err("No se pudo abrir el archivo".into()),
        };
        // Los vídeos de móvil en vertical se guardan apaisados con el giro aparte.
        let rotation = self.rotation();
        if let Some(gpu) = gpu.as_mut() {
            gpu.set_rotation(rotation);
        } else if rotation != 0 {
            gpu = GpuFrames::new().map(|mut g| {
                g.set_rotation(rotation);
                g
            });
        }
        // SAFETY: lector válido; tipos de medio locales.
        unsafe {
            let _ = reader.SetStreamSelection(MEDIA_SOURCE, false);
            let mut video = None;
            if with_video && reader.SetStreamSelection(FIRST_VIDEO_STREAM, true).is_ok() {
                let kind = MFCreateMediaType().map_err(|e| e.to_string())?;
                kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
                kind.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(|e| e.to_string())?;
                if reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &kind).is_ok()
                    && let Ok(current) = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM)
                {
                    let (w, h) = unpack(current.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0));
                    let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| (s as i32).unsigned_abs() as usize).unwrap_or(w as usize);
                    if w >= 2 && h >= 2 {
                        video = Some((w as usize, h as usize, stride));
                    }
                }
            }
            let mut audio = false;
            if reader.SetStreamSelection(FIRST_AUDIO_STREAM, true).is_ok() {
                let kind = MFCreateMediaType().map_err(|e| e.to_string())?;
                kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.to_string())?;
                kind.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).map_err(|e| e.to_string())?;
                kind.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 32).map_err(|e| e.to_string())?;
                kind.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, audio_rate).map_err(|e| e.to_string())?;
                kind.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels).map_err(|e| e.to_string())?;
                kind.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, channels * 4).map_err(|e| e.to_string())?;
                kind.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, channels * 4 * audio_rate).map_err(|e| e.to_string())?;
                audio = reader.SetCurrentMediaType(FIRST_AUDIO_STREAM, None, &kind).is_ok();
                if !audio {
                    let _ = reader.SetStreamSelection(FIRST_AUDIO_STREAM, false);
                }
            }
            if with_video
                && video.is_none()
                && let Some(codec) = self.missing_video_codec()
            {
                return Err(format!("Falta el decodificador de vídeo {codec} (Microsoft Store)"));
            }
            if video.is_none() && !audio {
                return Err("El archivo no tiene pistas de vídeo ni de audio".into());
            }
            if !start.is_zero() {
                let hns = i64::try_from(start.as_nanos() / 100).map_err(|_| String::from("Posición fuera de rango"))?;
                let position = PROPVARIANT::from(hns);
                reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &position).map_err(|e| e.to_string())?;
            }
            Ok(Reader {
                reader: Arc::new(Mutex::new(SendReader(reader))),
                video,
                audio: audio.then_some((audio_rate, channels as usize)),
                error: Mutex::new(None),
                gpu: Mutex::new(gpu),
            })
        }
    }
}

fn propvariant_u64(value: &PROPVARIANT) -> Option<u64> {
    u64::try_from(value).ok()
}

/// Una pasada de lectura por el archivo.
pub struct Reader {
    reader: Arc<Mutex<SendReader>>,
    video: Option<(usize, usize, usize)>,
    audio: Option<(u32, usize)>,
    error: Mutex<Option<String>>,
    /// Copia y giro en la GPU (ver `mf_gpu`).
    gpu: Mutex<Option<GpuFrames>>,
}

impl Reader {
    pub fn has_audio(&self) -> bool {
        self.audio.is_some()
    }

    pub fn has_video(&self) -> bool {
        self.video.is_some()
    }

    fn read(&self, stream: u32) -> Option<(IMFSample, i64)> {
        let reader = self.reader.lock();
        // SAFETY: lector válido bajo el Mutex; salidas locales.
        unsafe {
            loop {
                let (mut index, mut flags, mut ts) = (0u32, 0u32, 0i64);
                let mut sample = None;
                if let Err(e) = reader.0.ReadSample(stream, 0, Some(&mut index), Some(&mut flags), Some(&mut ts), Some(&mut sample)) {
                    *self.error.lock() = Some(e.to_string());
                    return None;
                }
                if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                    *self.error.lock() = Some("Error al leer el archivo".into());
                    return None;
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return None;
                }
                if let Some(sample) = sample {
                    return Some((sample, ts));
                }
            }
        }
    }

    /// Siguiente fotograma (`None` al acabar o sin vídeo).
    pub fn next_video(&self) -> Option<CMSampleBuffer> {
        let (w, h, stride) = self.video?;
        let (sample, ts) = self.read(FIRST_VIDEO_STREAM)?;
        // SAFETY: muestra válida.
        let duration = unsafe { sample.GetSampleDuration() }.unwrap_or(0);
        let mut gpu = self.gpu.lock();
        if let Some(frame) = gpu.as_mut().and_then(|gpu| gpu.frame(&sample, w as u32, h as u32)) {
            return Some(CMSampleBuffer::image(frame, CMTime::from_hns(ts), CMTime::from_hns(duration)));
        }
        // SAFETY: muestra válida; el búfer se bloquea y desbloquea en pareja.
        let data = unsafe {
            let buffer = sample.ConvertToContiguousBuffer().ok()?;
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            buffer.Lock(&mut ptr, None, Some(&mut len)).ok()?;
            let src = std::slice::from_raw_parts(ptr.cast_const(), len as usize);
            let stride = stride.max(w);
            // El plano de croma empieza tras el alto alineado a 16 en algunos decodificadores.
            let rows = if src.len() >= stride * h.next_multiple_of(16) * 3 / 2 { h.next_multiple_of(16) } else { h };
            let mut data = vec![0u8; w * h + w * (h / 2)];
            let ok = src.len() >= stride * rows + stride * (h / 2);
            if ok {
                for y in 0..h {
                    data[y * w..][..w].copy_from_slice(&src[y * stride..][..w]);
                }
                for y in 0..h / 2 {
                    data[w * h + y * w..][..w].copy_from_slice(&src[stride * rows + y * stride..][..w]);
                }
            }
            let _ = buffer.Unlock();
            ok.then_some(data)?
        };
        let (w, h) = (w & !1, h & !1);
        let data = if data.len() == w * h * 3 / 2 { data } else { data[..w * h * 3 / 2].to_vec() };
        let frame = PixelBuffer::from_bytes(w, h, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, ColorMatrix::Bt709, data)?;
        let frame = match gpu.as_mut() {
            Some(gpu) => gpu.rotated(frame)?,
            None => frame,
        };
        Some(CMSampleBuffer::image(frame, CMTime::from_hns(ts), CMTime::from_hns(duration)))
    }

    /// Siguiente bloque de audio (`None` al acabar o sin audio).
    pub fn next_audio(&self) -> Option<CMSampleBuffer> {
        let (rate, channels) = self.audio?;
        let (sample, ts) = self.read(FIRST_AUDIO_STREAM)?;
        // SAFETY: muestra válida; el búfer se bloquea y desbloquea en pareja.
        let samples: Arc<[f32]> = unsafe {
            let buffer = sample.ConvertToContiguousBuffer().ok()?;
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            buffer.Lock(&mut ptr, None, Some(&mut len)).ok()?;
            let count = len as usize / 4;
            let data: Vec<f32> = (0..count).map(|i| ptr.cast::<f32>().add(i).read_unaligned()).collect();
            let _ = buffer.Unlock();
            data.into()
        };
        Some(CMSampleBuffer::audio(samples, channels, rate, CMTime::from_hns(ts)))
    }

    /// Termina la pasada y devuelve el error si falló.
    pub fn finish(&self) -> Option<String> {
        self.error.lock().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cm::SampleBufferExt;

    /// Vídeo de móvil en vertical: guardado apaisado (1280×720) con giro de
    /// 90° en los metadatos y una franja roja arriba de la imagen vertical.
    const PHONE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/phone-rotated.mp4");

    #[test]
    #[ignore = "necesita Media Foundation y la GPU"]
    fn phone_videos_come_out_upright() {
        let asset = Asset::open(PHONE);
        assert_eq!(asset.missing_video_codec(), None);
        let reader = asset.reader(Duration::ZERO, true, 48_000, 2).unwrap();
        let sample = reader.next_video().expect("frame");
        let frame = sample.image().expect("imagen");
        assert_eq!((frame.width(), frame.height()), (720, 1280));
        let lock = frame.lock_read().unwrap();
        let luma = lock.plane(0).unwrap();
        let chroma = lock.plane(1).unwrap();
        // Rojo arriba (Cr alto), azul abajo (Cb alto).
        let cr = |y: usize| chroma.data[(y / 2) * chroma.stride + 360 + 1];
        let cb = |y: usize| chroma.data[(y / 2) * chroma.stride + 360];
        println!("arriba Y={} Cb={} Cr={}; abajo Cb={} Cr={}", luma.data[50 * luma.stride + 360], cb(50), cr(50), cb(1200), cr(1200));
        assert!(cr(50) > 180, "arriba debe ser rojo");
        assert!(cb(1200) > 150 && cr(1200) < 140, "abajo debe ser azul");
    }
}
