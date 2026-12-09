//! Tiempos y muestras de medios con la forma de CoreMedia (`CMTime`,
//! `CMSampleBuffer`): lo que entregan la captura, el lector de archivos y el
//! codificador.

use crate::cv::PixelBuffer;
use std::sync::Arc;
use std::time::Instant;

/// Banderas de un `CMTime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CMTimeFlags(pub u32);

#[allow(non_upper_case_globals)]
impl CMTimeFlags {
    pub const Valid: Self = Self(1);
    pub const HasBeenRounded: Self = Self(2);
    pub const PositiveInfinity: Self = Self(4);
    pub const NegativeInfinity: Self = Self(8);
    pub const Indefinite: Self = Self(16);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for CMTimeFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Tiempo racional (`value / timescale` segundos).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CMTime {
    pub value: i64,
    pub timescale: i32,
    pub flags: CMTimeFlags,
    pub epoch: i64,
}

impl CMTime {
    pub const INVALID: Self = Self { value: 0, timescale: 0, flags: CMTimeFlags(0), epoch: 0 };

    pub fn new(value: i64, timescale: i32) -> Self {
        Self { value, timescale, flags: CMTimeFlags::Valid, epoch: 0 }
    }

    /// En unidades de 100 ns (las de Media Foundation).
    pub fn to_hns(self) -> Option<i64> {
        let s = seconds(self);
        s.is_finite().then(|| (s * 10_000_000.0).round() as i64)
    }

    pub fn from_hns(hns: i64) -> Self {
        Self::new(hns, 10_000_000)
    }
}

/// `CMTimeGetSeconds`: NaN si no es válido o es indefinido, ±∞ en los infinitos.
pub fn seconds(t: CMTime) -> f64 {
    if !t.flags.contains(CMTimeFlags::Valid) || t.flags.contains(CMTimeFlags::Indefinite) {
        f64::NAN
    } else if t.flags.contains(CMTimeFlags::PositiveInfinity) {
        f64::INFINITY
    } else if t.flags.contains(CMTimeFlags::NegativeInfinity) {
        f64::NEG_INFINITY
    } else if t.timescale == 0 {
        f64::NAN
    } else {
        t.value as f64 / t.timescale as f64
    }
}

/// Reloj de una muestra: el instante del reloj del sistema que corresponde a
/// su tiempo cero (`CMClock` de la versión de macOS).
#[derive(Clone, Copy, Debug)]
pub struct CMClock {
    pub origin: Instant,
}

/// Segundos que han pasado desde `time` (en el reloj `clock`) según el reloj del sistema.
pub fn host_age_secs(time: CMTime, clock: &CMClock) -> f64 {
    let at = seconds(time);
    if !at.is_finite() {
        return f64::NAN;
    }
    clock.origin.elapsed().as_secs_f64() - at
}

/// Audio PCM de una muestra, prestado mientras dura la llamada.
pub enum Pcm<'a> {
    /// Float32 en dos planos (izquierda, derecha).
    F32Planar(&'a [f32], &'a [f32]),
    /// Float32 intercalado con `channels` canales.
    F32Interleaved(&'a [f32], usize),
    /// Int16 intercalado con `channels` canales.
    I16Interleaved(&'a [i16], usize),
}

/// Audio PCM de una muestra y su formato.
pub struct AudioPcm<'a> {
    pub frames: usize,
    /// Frecuencia de muestreo (0 si no la declara).
    pub rate: u32,
    pub data: Pcm<'a>,
}

/// No se pudo leer el audio de una muestra.
#[derive(Clone, Copy, Debug)]
pub struct AudioReadError {
    pub status: i32,
    pub needed: usize,
}

/// Contenido de una muestra.
#[derive(Clone, Debug)]
pub enum SampleData {
    /// Imagen sin comprimir.
    Image(PixelBuffer),
    /// Audio float32 intercalado.
    Audio { samples: Arc<[f32]>, channels: usize, rate: u32 },
    /// Vídeo comprimido (AVCC) con su descripción de formato.
    Encoded { data: Arc<[u8]>, keyframe: bool, atoms: Arc<Vec<(String, Vec<u8>)>> },
}

/// Muestra de medios: imagen, audio o vídeo comprimido con sus tiempos.
#[derive(Clone, Debug)]
pub struct CMSampleBuffer {
    pub pts: CMTime,
    pub dts: CMTime,
    pub duration: CMTime,
    pub data: SampleData,
}

impl CMSampleBuffer {
    pub fn image(buffer: PixelBuffer, pts: CMTime, duration: CMTime) -> Self {
        Self { pts, dts: CMTime::INVALID, duration, data: SampleData::Image(buffer) }
    }

    pub fn audio(samples: Arc<[f32]>, channels: usize, rate: u32, pts: CMTime) -> Self {
        let frames = samples.len() / channels.max(1);
        let duration = CMTime::new(frames as i64, rate.max(1) as i32);
        Self { pts, dts: CMTime::INVALID, duration, data: SampleData::Audio { samples, channels, rate } }
    }
}

/// Lectura de `CMSampleBuffer` (mismos métodos que en la versión de macOS).
pub trait SampleBufferExt {
    fn pts(&self) -> CMTime;
    fn dts(&self) -> CMTime;
    fn duration_time(&self) -> CMTime;
    fn sample_count(&self) -> usize;
    fn image(&self) -> Option<PixelBuffer>;
    fn data_len(&self) -> usize;
    fn append_data(&self, out: &mut Vec<u8>, len: usize) -> bool;
    fn copy_f32(&self, out: &mut Vec<f32>) -> bool;
    fn is_keyframe(&self) -> bool;
    fn format_atom(&self, name: &str) -> Option<Vec<u8>>;
    fn audio_pcm<R>(&self, f: impl FnOnce(AudioPcm<'_>) -> R) -> Result<Option<R>, AudioReadError>;
}

impl SampleBufferExt for CMSampleBuffer {
    fn pts(&self) -> CMTime {
        self.pts
    }

    fn dts(&self) -> CMTime {
        self.dts
    }

    fn duration_time(&self) -> CMTime {
        self.duration
    }

    fn sample_count(&self) -> usize {
        match &self.data {
            SampleData::Image(_) | SampleData::Encoded { .. } => 1,
            SampleData::Audio { samples, channels, .. } => samples.len() / (*channels).max(1),
        }
    }

    fn image(&self) -> Option<PixelBuffer> {
        match &self.data {
            SampleData::Image(buffer) => Some(buffer.clone()),
            _ => None,
        }
    }

    fn data_len(&self) -> usize {
        match &self.data {
            SampleData::Encoded { data, .. } => data.len(),
            SampleData::Audio { samples, .. } => samples.len() * 4,
            SampleData::Image(_) => 0,
        }
    }

    fn append_data(&self, out: &mut Vec<u8>, len: usize) -> bool {
        match &self.data {
            SampleData::Encoded { data, .. } if len <= data.len() => {
                out.extend_from_slice(&data[..len]);
                true
            }
            _ => false,
        }
    }

    fn copy_f32(&self, out: &mut Vec<f32>) -> bool {
        out.clear();
        match &self.data {
            SampleData::Audio { samples, .. } => {
                out.extend_from_slice(samples);
                true
            }
            _ => false,
        }
    }

    fn is_keyframe(&self) -> bool {
        match &self.data {
            SampleData::Encoded { keyframe, .. } => *keyframe,
            _ => true,
        }
    }

    fn format_atom(&self, name: &str) -> Option<Vec<u8>> {
        match &self.data {
            SampleData::Encoded { atoms, .. } => atoms.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()),
            _ => None,
        }
    }

    fn audio_pcm<R>(&self, f: impl FnOnce(AudioPcm<'_>) -> R) -> Result<Option<R>, AudioReadError> {
        let SampleData::Audio { samples, channels, rate } = &self.data else { return Ok(None) };
        let channels = (*channels).max(1);
        let frames = samples.len() / channels;
        if frames == 0 {
            return Ok(None);
        }
        let data = Pcm::F32Interleaved(&samples[..frames * channels], channels);
        Ok(Some(f(AudioPcm { frames, rate: *rate, data })))
    }
}
