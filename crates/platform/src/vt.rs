//! Sesión de compresión de vídeo (la de VideoToolbox en la versión de macOS)
//! sobre los codificadores H.264/HEVC de Media Foundation.
//!
//! El motor la configura igual que antes, con propiedades (`set`) cuyas claves
//! son las de VideoToolbox; aquí se traducen a `ICodecAPI` al preparar la
//! sesión. Las muestras codificadas llegan al callback como `CMSampleBuffer`
//! en formato AVCC con su átomo `avcC`/`hvcC`.

use crate::cf::{CFDictionary, CFRetained, CFString, CFType};
use crate::cm::{CMSampleBuffer, CMTime};
use crate::cv::PixelBuffer;

/// Códecs (los códigos de cuatro letras de CoreMedia).
#[allow(non_upper_case_globals)]
pub const kCMVideoCodecType_H264: u32 = u32::from_be_bytes(*b"avc1");
#[allow(non_upper_case_globals)]
pub const kCMVideoCodecType_HEVC: u32 = u32::from_be_bytes(*b"hvc1");

/// La sesión ya no sirve (el controlador se reinició o el dispositivo se perdió).
pub const INVALID_SESSION: i32 = -12903;
/// El codificador falló.
pub const ENCODER_MALFUNCTION: i32 = -12911;

pub use crate::mf_encoder::hardware_encoders;

/// Sesión de compresión.
pub struct CompressionSession {
    inner: crate::mf_encoder::Encoder,
}

impl CompressionSession {
    /// Crea la sesión. `on_output` se llama (en un hilo del codificador) con
    /// cada muestra codificada o con el estado de error si un frame falla.
    pub fn new(
        width: i32,
        height: i32,
        codec: u32,
        encoder_spec: Option<&CFDictionary>,
        source: Option<(u32, u32, u32)>,
        on_output: impl Fn(Result<&CMSampleBuffer, i32>) + Send + Sync + 'static,
    ) -> Result<Self, i32> {
        let inner = crate::mf_encoder::Encoder::new(width, height, codec, encoder_spec, source, Box::new(on_output))?;
        Ok(Self { inner })
    }

    /// Cambia una propiedad (`kVTCompressionPropertyKey_*`). Devuelve el estado.
    pub fn set(&self, key: &CFString, value: &CFType) -> i32 {
        self.inner.set(key.as_str(), value.value().clone())
    }

    /// Lee una propiedad.
    pub fn get(&self, key: &CFString) -> Option<CFRetained<CFType>> {
        self.inner.get(key.as_str())
    }

    pub fn prepare(&self) -> i32 {
        self.inner.prepare()
    }

    /// Envía un frame. Su resultado llega al callback.
    pub fn encode(&self, frame: &PixelBuffer, pts: CMTime, duration: CMTime, options: Option<&CFDictionary>) -> i32 {
        let force_key = options
            .and_then(|o| o.bool(crate::consts::kVTEncodeFrameOptionKey_ForceKeyFrame()))
            .unwrap_or(false);
        self.inner.encode(frame, pts, duration, force_key, false)
    }

    /// Codifica un frame que no llega al callback y espera a que termine.
    pub fn warm_up(&self, frame: &PixelBuffer, pts: CMTime, duration: CMTime) -> i32 {
        let status = self.inner.encode(frame, pts, duration, false, true);
        if status != 0 {
            return status;
        }
        self.complete(pts)
    }

    /// Espera a los frames pendientes.
    pub fn complete(&self, _until: CMTime) -> i32 {
        self.inner.flush()
    }

    /// Invalida la sesión inmediatamente sin esperar a frames pendientes.
    pub fn invalidate(&self) {
        self.inner.invalidate();
    }
}
