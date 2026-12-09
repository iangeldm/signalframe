//! Codificador AAC-LC (el `AudioConverter` de la versión de macOS) con el MFT
//! AAC de Media Foundation. Admite 96, 128, 160 y 192 kbps; otros bitrates se
//! ajustan al más cercano.

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

/// Codifica bloques de PCM float32 intercalado en paquetes AAC-LC crudos.
pub struct AacEncoder {
    transform: IMFTransform,
    channels: u32,
    frames_per_packet: u32,
    sample_rate: u32,
    output_rate: u32,
    out: Vec<u8>,
    /// PCM de 16 bits ya remuestreado pendiente de entrar al codificador.
    pcm: Vec<i16>,
    /// Remuestreo lineal: posición fraccionaria y última muestra del bloque anterior.
    phase: f64,
    last: Vec<f32>,
    time: i64,
}

// SAFETY: el MFT AAC es libre de hilos y todos los usos pasan por `&mut self`.
unsafe impl Send for AacEncoder {}

/// CLSID_AACMFTEncoder.
const AAC_ENCODER: windows::core::GUID = windows::core::GUID::from_u128(0x93af0c51_2275_45d2_a35b_f2ba21caed00);

/// Bitrates que admite el codificador de Windows (bytes por segundo).
const RATES: [u32; 4] = [12_000, 16_000, 20_000, 24_000];

/// Bitrate (bps) más cercano de los que admite Windows.
pub fn supported_bitrate(bps: u32) -> u32 {
    let bytes = bps / 8;
    RATES.iter().copied().min_by_key(|r| r.abs_diff(bytes)).unwrap_or(16_000) * 8
}

impl AacEncoder {
    /// `frames_per_packet` es el tamaño de bloque de `encode` (1024 en AAC-LC).
    /// Si `output_rate` no es `sample_rate`, el audio se remuestrea.
    pub fn new(sample_rate: u32, output_rate: u32, channels: u32, frames_per_packet: u32, bitrate_bps: u32) -> Result<Self, i32> {
        if !(8_000..=384_000).contains(&sample_rate)
            || !matches!(output_rate, 44_100 | 48_000)
            || !(1..=2).contains(&channels)
            || !(1..=4096).contains(&frames_per_packet)
        {
            return Err(-50);
        }
        if !crate::com::media_foundation() {
            return Err(-1);
        }
        let bytes = supported_bitrate(bitrate_bps) / 8;
        if bytes * 8 != bitrate_bps {
            log::info!("AAC: {bitrate_bps} bps no lo admite Windows; se usa {} bps", bytes * 8);
        }
        // SAFETY: tipos locales recién creados; el MFT se configura antes de usarlo.
        let transform = unsafe {
            let transform: IMFTransform = CoCreateInstance(&AAC_ENCODER, None, CLSCTX_INPROC_SERVER).map_err(|e| e.code().0)?;
            let input = MFCreateMediaType().map_err(|e| e.code().0)?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.code().0)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(|e| e.code().0)?;
            input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e.code().0)?;
            input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, output_rate).map_err(|e| e.code().0)?;
            input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels).map_err(|e| e.code().0)?;
            let output = MFCreateMediaType().map_err(|e| e.code().0)?;
            output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.code().0)?;
            output.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(|e| e.code().0)?;
            output.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e.code().0)?;
            output.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, output_rate).map_err(|e| e.code().0)?;
            output.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels).map_err(|e| e.code().0)?;
            output.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes).map_err(|e| e.code().0)?;
            // Paquetes crudos (sin ADTS), como AudioToolbox.
            output.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0).map_err(|e| e.code().0)?;
            output.SetUINT32(&MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, 0x29).map_err(|e| e.code().0)?;
            transform.SetInputType(0, &input, 0).map_err(|e| e.code().0)?;
            transform.SetOutputType(0, &output, 0).map_err(|e| e.code().0)?;
            let _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
            transform
        };
        Ok(Self {
            transform,
            channels,
            frames_per_packet,
            sample_rate,
            output_rate,
            out: Vec::with_capacity(8192),
            pcm: Vec::new(),
            phase: 0.0,
            last: vec![0.0; channels as usize],
            time: 0,
        })
    }

    /// Frames de retardo del codificador (el primer paquete es de preparación).
    pub fn leading_frames(&self) -> u32 {
        self.frames_per_packet
    }

    fn resample(&mut self, pcm: &[f32]) {
        let ch = self.channels as usize;
        let to_i16 = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        if self.sample_rate == self.output_rate {
            self.pcm.extend(pcm.iter().map(|&v| to_i16(v)));
            return;
        }
        let frames = pcm.len() / ch;
        let step = self.sample_rate as f64 / self.output_rate as f64;
        let at = |i: isize, c: usize| if i < 0 { self.last[c] } else { pcm[i as usize * ch + c] };
        // `pos` cuenta desde la primera muestra del bloque; -1 es la última del anterior.
        let mut pos = self.phase;
        while pos <= frames as f64 - 1.0 {
            let i = pos.floor() as isize;
            let t = (pos - i as f64) as f32;
            for c in 0..ch {
                let (a, b) = (at(i, c), at((i + 1).min(frames as isize - 1), c));
                self.pcm.push(to_i16(a + (b - a) * t));
            }
            pos += step;
        }
        self.phase = pos - frames as f64;
        for c in 0..ch {
            self.last[c] = pcm[(frames - 1) * ch + c];
        }
    }

    /// Codifica exactamente un bloque (`frames_per_packet` frames intercalados).
    /// Devuelve el paquete AAC crudo, o `None` si el codificador aún lo retiene.
    pub fn encode(&mut self, pcm: &[f32]) -> Result<Option<&[u8]>, i32> {
        let samples = (self.frames_per_packet as usize).saturating_mul(self.channels as usize);
        if pcm.len() != samples {
            return Err(-50);
        }
        self.resample(pcm);
        let block = 1024 * self.channels as usize;
        // SAFETY: búferes de Media Foundation creados aquí con su tamaño; se
        // bloquean y desbloquean en pareja; el MFT es propio.
        unsafe {
            while self.pcm.len() >= block {
                let bytes = (block * 2) as u32;
                let buffer = MFCreateMemoryBuffer(bytes).map_err(|e| e.code().0)?;
                let mut ptr = std::ptr::null_mut();
                buffer.Lock(&mut ptr, None, None).map_err(|e| e.code().0)?;
                std::ptr::copy_nonoverlapping(self.pcm.as_ptr().cast::<u8>(), ptr, bytes as usize);
                buffer.Unlock().map_err(|e| e.code().0)?;
                buffer.SetCurrentLength(bytes).map_err(|e| e.code().0)?;
                self.pcm.drain(..block);
                let sample = MFCreateSample().map_err(|e| e.code().0)?;
                sample.AddBuffer(&buffer).map_err(|e| e.code().0)?;
                let duration = 1024 * 10_000_000 / self.output_rate as i64;
                let _ = sample.SetSampleTime(self.time);
                let _ = sample.SetSampleDuration(duration);
                self.time += duration;
                self.transform.ProcessInput(0, &sample, 0).map_err(|e| e.code().0)?;
            }
            self.out.clear();
            let info = self.transform.GetOutputStreamInfo(0).map_err(|e| e.code().0)?;
            let out_sample = MFCreateSample().map_err(|e| e.code().0)?;
            let out_buffer = MFCreateMemoryBuffer(info.cbSize.max(8192)).map_err(|e| e.code().0)?;
            out_sample.AddBuffer(&out_buffer).map_err(|e| e.code().0)?;
            let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: std::mem::ManuallyDrop::new(Some(out_sample)),
                dwStatus: 0,
                pEvents: std::mem::ManuallyDrop::new(None),
            }];
            let mut status = 0u32;
            let result = self.transform.ProcessOutput(0, &mut buffers, &mut status);
            drop(std::mem::ManuallyDrop::take(&mut buffers[0].pSample));
            drop(std::mem::ManuallyDrop::take(&mut buffers[0].pEvents));
            match result {
                Ok(()) => {}
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                Err(e) => return Err(e.code().0),
            }
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            out_buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(|e| e.code().0)?;
            self.out.extend_from_slice(std::slice::from_raw_parts(ptr.cast_const(), len as usize));
            let _ = out_buffer.Unlock();
        }
        Ok((!self.out.is_empty()).then_some(self.out.as_slice()))
    }

    /// Descarta lo que retiene el codificador (tras una discontinuidad).
    pub fn reset(&mut self) {
        self.pcm.clear();
        self.phase = 0.0;
        self.last.iter_mut().for_each(|v| *v = 0.0);
        // SAFETY: MFT propio; mensaje sin parámetros.
        unsafe {
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
        }
    }
}
