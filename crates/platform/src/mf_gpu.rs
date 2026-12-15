//! Frames de Media Foundation sin pasar por la CPU (cámaras y vídeos).
//!
//! El `IMFSourceReader` recibe un `IMFDXGIDeviceManager` sobre el dispositivo
//! compartido: el decodificador (MJPEG de la cámara, H.264/HEVC del archivo) y
//! la conversión a NV12 van en la GPU, y cada muestra trae una textura. Se copia
//! (`CopySubresourceRegion`, en la GPU) a un buffer propio del pool, porque la
//! textura de la muestra vuelve al decodificador en cuanto se suelta. Si la
//! muestra no trae textura (decodificador por software), quien llama usa la
//! copia por memoria de siempre.
//!
//! Los vídeos grabados en vertical (`MF_MT_VIDEO_ROTATION`) se giran con el
//! procesador de vídeo de la GPU.

use crate::cv::{BufferPool, ColorMatrix, PixelBuffer, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange};
use crate::gfx::{Device, Scaler};
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, ID3D11Texture2D};
use windows::Win32::Media::MediaFoundation::*;
use windows::core::Interface;

pub(crate) struct GpuFrames {
    device: Device,
    manager: IMFDXGIDeviceManager,
    pool: Option<BufferPool>,
    /// Giro (grados en sentido horario) y su escalador con el pool del resultado.
    rotation: u32,
    rotate: Option<(Scaler, BufferPool)>,
}

// SAFETY: el administrador de dispositivos de Media Foundation y el dispositivo
// D3D11 (con protección multihilo) son libres de hilos.
unsafe impl Send for GpuFrames {}

impl GpuFrames {
    pub(crate) fn new() -> Option<Self> {
        let device = Device::shared()?;
        let mut token = 0u32;
        let mut manager = None;
        // SAFETY: salidas locales; el dispositivo es válido y multihilo.
        unsafe {
            MFCreateDXGIDeviceManager(&mut token, &mut manager).ok()?;
            let manager = manager?;
            manager.ResetDevice(device.raw(), token).ok()?;
            Some(Self { device, manager, pool: None, rotation: 0, rotate: None })
        }
    }

    /// Atributos para crear el lector con decodificación y conversión en la GPU
    /// (`false`, sin tocarlos, con `SIGNALFRAME_MF_CPU=1`: todo en la CPU).
    pub(crate) fn configure(&self, attrs: &IMFAttributes) -> bool {
        if std::env::var_os("SIGNALFRAME_MF_CPU").is_some_and(|v| v == "1") {
            return false;
        }
        // SAFETY: atributos válidos; el administrador vive lo que el lector (lo retiene).
        unsafe {
            let _ = attrs.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &self.manager);
            let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
            let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1);
        }
        true
    }

    /// Gira los frames `degrees` en sentido horario (0, 90, 180, 270).
    pub(crate) fn set_rotation(&mut self, degrees: u32) {
        let degrees = if matches!(degrees, 90 | 180 | 270) { degrees } else { 0 };
        if degrees != self.rotation {
            self.rotation = degrees;
            self.rotate = None;
        }
    }

    /// La imagen de `sample` (NV12 de `w`×`h`) en un buffer propio, girada si
    /// hace falta. `None` si la muestra no trae una textura de la GPU.
    pub(crate) fn frame(&mut self, sample: &IMFSample, w: u32, h: u32) -> Option<PixelBuffer> {
        let (w, h) = (w & !1, h & !1);
        // SAFETY: muestra válida; la textura y el índice salen de su búfer DXGI.
        let (texture, index) = unsafe {
            let buffer = sample.GetBufferByIndex(0).ok()?;
            let dxgi: IMFDXGIBuffer = buffer.cast().ok()?;
            let mut texture: Option<ID3D11Texture2D> = None;
            dxgi.GetResource(&ID3D11Texture2D::IID, (&raw mut texture).cast()).ok()?;
            (texture?, dxgi.GetSubresourceIndex().ok()?)
        };
        if self.pool.as_ref().is_none_or(|p| (p.width, p.height) != (w, h)) {
            self.pool = BufferPool::new(w, h, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, ColorMatrix::Bt709);
            self.rotate = None;
        }
        let out = self.pool.as_ref()?.next()?;
        let (_, target) = out.d3d()?;
        let region = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
        {
            let _lock = self.device.lock();
            // SAFETY: texturas NV12 del mismo dispositivo; la región cabe en ambas.
            unsafe { self.device.context().CopySubresourceRegion(target, 0, 0, 0, 0, &texture, index, Some(&region)) };
        }
        self.rotated(out)
    }

    /// Gira un frame NV12 que ya está en la GPU (o lo sube): para los que
    /// llegan por memoria.
    pub(crate) fn rotated(&mut self, frame: PixelBuffer) -> Option<PixelBuffer> {
        if self.rotation == 0 {
            return Some(frame);
        }
        let (w, h) = (frame.width() as u32, frame.height() as u32);
        let out_size = if self.rotation == 180 { (w, h) } else { (h, w) };
        if self.rotate.as_ref().is_none_or(|(s, _)| s.sizes() != ((w, h), out_size)) {
            let scaler = Scaler::rotated(&self.device, (w, h), out_size, self.rotation)?;
            let pool = BufferPool::new(out_size.0, out_size.1, frame.pixel_format(), ColorMatrix::Bt709)?;
            self.rotate = Some((scaler, pool));
        }
        let (scaler, pool) = self.rotate.as_ref()?;
        let (_, source) = frame.d3d()?;
        let out = pool.next()?;
        let (_, target) = out.d3d()?;
        scaler.run(source, target).then_some(out)
    }
}

/// Nombre del códec de un subtipo de vídeo (para los avisos).
pub(crate) fn codec_name(subtype: &windows::core::GUID) -> Option<&'static str> {
    Some(match *subtype {
        s if s == MFVideoFormat_HEVC || s == MFVideoFormat_HEVC_ES => "HEVC (H.265)",
        s if s == MFVideoFormat_AV1 => "AV1",
        s if s == MFVideoFormat_VP90 => "VP9",
        s if s == MFVideoFormat_VP80 => "VP8",
        s if s == MFVideoFormat_H264 => "H.264",
        s if s == MFVideoFormat_MPEG2 => "MPEG-2",
        _ => return None,
    })
}
