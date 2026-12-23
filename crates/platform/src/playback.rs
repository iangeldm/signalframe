// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Sonido hacia los altavoces o auriculares (WASAPI): para oírse con los
//! filtros puestos y para los sonidos del soundboard.

use crate::capture_win::{default_render_id, enumerator, float_format};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient,
    IAudioRenderClient, eConsole, eRender,
};
use windows::Win32::System::Com::CLSCTX_ALL;

/// Windows (anterior a la 2004) no sabe quitar lo que suena en SignalFrame del
/// audio del sistema: reproducir algo lo metería también en el directo.
pub fn leaks_into_system_audio() -> bool {
    crate::capture_win::LOOPBACK_HAS_OWN_AUDIO.load(Ordering::Relaxed)
}

/// Lo que se deja en el búfer del dispositivo: poco, para oírse sin retraso.
const TARGET: Duration = Duration::from_millis(20);

/// Suena por la salida predeterminada de Windows hasta que se suelta. Si esa
/// salida cambia (se conectan unos auriculares), sigue por la nueva.
pub struct Playback {
    stop: Arc<AtomicBool>,
}

impl Playback {
    /// `fill` rellena cada bloque (float32 estéreo intercalado a `rate`), que
    /// llega a cero.
    pub fn start(rate: u32, fill: impl Fn(&mut [f32]) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        crate::process::spawn_detached("signalframe-playback", move || {
            crate::com::ensure();
            crate::process::set_thread_qos(crate::process::ThreadQos::UserInteractive);
            let mut warned = false;
            while !thread_stop.load(Ordering::Acquire) {
                match play(rate, &fill, &thread_stop) {
                    Ok(()) => warned = false,
                    Err(e) => {
                        if !warned {
                            log::warn!("No se pudo reproducir por la salida de audio: {e}");
                            warned = true;
                        }
                        std::thread::sleep(Duration::from_millis(500));
                    }
                }
            }
        });
        Self { stop }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Reproduce hasta que se pide parar o cambia la salida predeterminada.
fn play(rate: u32, fill: &dyn Fn(&mut [f32]), stop: &AtomicBool) -> Result<(), String> {
    let output = default_render_id();
    let format = float_format(rate, 2);
    let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    // SAFETY: cliente de audio de este hilo; el formato vive durante la
    // inicialización y cada búfer se devuelve antes de pedir el siguiente.
    unsafe {
        let device = enumerator().ok_or("sin dispositivos")?.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|e| e.to_string())?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        client
            .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, (&raw const format).cast(), None)
            .map_err(|e| e.to_string())?;
        let render: IAudioRenderClient = client.GetService().map_err(|e| e.to_string())?;
        let size = client.GetBufferSize().map_err(|e| e.to_string())?;
        let target = ((u128::from(rate) * TARGET.as_millis() / 1000) as u32).min(size);
        client.Start().map_err(|e| e.to_string())?;
        let mut last_check = Instant::now();
        while !stop.load(Ordering::Acquire) {
            let queued = client.GetCurrentPadding().map_err(|e| e.to_string())?;
            let frames = target.saturating_sub(queued);
            if frames > 0 {
                let data = render.GetBuffer(frames).map_err(|e| e.to_string())?;
                let block = std::slice::from_raw_parts_mut(data.cast::<f32>(), frames as usize * 2);
                block.fill(0.0);
                crate::from_system(|| fill(block));
                render.ReleaseBuffer(frames, 0).map_err(|e| e.to_string())?;
            }
            if last_check.elapsed() >= Duration::from_secs(1) {
                last_check = Instant::now();
                if default_render_id() != output {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = client.Stop();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::SampleHandler;
    use crate::media::{HostClock, SampleBuffer, SampleData};
    use parking_lot::Mutex;

    const RATE: u32 = 48_000;
    const TONE: f32 = 3_137.0;

    #[derive(Default)]
    struct Recording(Mutex<Vec<f32>>);

    impl SampleHandler for Recording {
        fn video(&self, _: &SampleBuffer, _: Option<&HostClock>) {}

        fn audio(&self, sample: &SampleBuffer, _: Option<&HostClock>) {
            if let SampleData::Audio { samples, .. } = &sample.data {
                self.0.lock().extend(samples.iter().step_by(2));
            }
        }
    }

    /// Amplitud del tono dentro de lo grabado (Goertzel).
    fn tone_level(samples: &[f32]) -> f32 {
        let k = 2.0 * (std::f32::consts::TAU * TONE / RATE as f32).cos();
        let levels = samples.chunks_exact(4_800).map(|chunk| {
            let (mut a, mut b) = (0f32, 0f32);
            for s in chunk {
                (a, b) = (s + k * a - b, a);
            }
            2.0 * (a * a + b * b - k * a * b).max(0.0).sqrt() / chunk.len() as f32
        });
        levels.fold(0.0, f32::max)
    }

    /// Lo que reproduce la app no vuelve a entrar por el audio del sistema: si
    /// no, la voz monitorizada saldría dos veces en el directo.
    #[test]
    #[ignore = "suena un tono flojo por la salida de audio durante dos segundos"]
    fn what_we_play_is_not_captured_as_system_audio() {
        let phase = Mutex::new(0u32);
        let _playback = Playback::start(RATE, move |block| {
            let mut n = phase.lock();
            for frame in block.as_chunks_mut::<2>().0 {
                *frame = [(std::f32::consts::TAU * TONE * *n as f32 / RATE as f32).sin() * 0.05; 2];
                *n = (*n + 1) % RATE;
            }
        });
        let (own, system) = (Arc::new(Recording::default()), Arc::new(Recording::default()));
        let end = Instant::now() + Duration::from_secs(2);
        std::thread::scope(|scope| {
            for (include, recording) in [(true, own.clone()), (false, system.clone())] {
                scope.spawn(move || {
                    crate::com::ensure();
                    let handler: Arc<dyn SampleHandler> = recording;
                    crate::capture_win::own_process_audio(include, RATE, &handler, &|| Instant::now() < end).unwrap();
                });
            }
        });
        let (own, system) = (tone_level(&own.0.lock()), tone_level(&system.0.lock()));
        assert!(own > 0.02, "el tono sí ha sonado: {own}");
        assert!(system < own / 100.0, "y no está en el audio del sistema: {system}");
    }
}
