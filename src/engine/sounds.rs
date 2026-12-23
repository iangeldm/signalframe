//! Soundboard: sonidos sueltos que se disparan con un botón o un atajo y suenan
//! en la mezcla. Se decodifican la primera vez que se usan y los suma el hilo de
//! audio que ya existe; sin sonidos en marcha no gasta nada.

use super::audio::{BLOCK_FRAMES, CHANNELS, SAMPLE_RATE};
use crate::config::Sound;
use parking_lot::Mutex;
use platform::av::Asset;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

/// Lo más largo que suena de un archivo (unos 57 MB decodificados).
const MAX_SAMPLES: usize = SAMPLE_RATE as usize * CHANNELS * 300;
/// Los más cortos que esto se quedan en memoria para la próxima vez.
const KEEP_SAMPLES: usize = SAMPLE_RATE as usize * CHANNELS * 30;
/// Sonidos a la vez.
const MAX_VOICES: usize = 16;

/// Un sonido decodificado, o a medio decodificar: empieza a sonar enseguida.
#[derive(Default)]
struct Clip {
    samples: Mutex<Vec<i16>>,
    done: AtomicBool,
    failed: AtomicBool,
    /// Ya no lo quiere nadie: se deja de decodificar.
    cancelled: AtomicBool,
}

impl Clip {
    fn load(path: String) -> Arc<Self> {
        let clip = Arc::new(Self::default());
        let target = clip.clone();
        platform::process::spawn_detached("signalframe-sound", move || {
            if let Err(e) = target.decode(&path) {
                log::warn!("No se pudo reproducir un sonido: {e}");
                target.failed.store(true, Ordering::Release);
            }
            target.done.store(true, Ordering::Release);
        });
        clip
    }

    fn decode(&self, path: &str) -> Result<(), String> {
        let reader = Asset::open(path).reader(Duration::ZERO, false, SAMPLE_RATE, CHANNELS as u32)?;
        let mut block = Vec::new();
        let mut total = 0;
        while total < MAX_SAMPLES && !self.cancelled.load(Ordering::Relaxed) {
            let Some(sample) = reader.next_audio() else { break };
            platform::media::SampleBufferExt::copy_f32(&sample, &mut block);
            total += block.len();
            self.samples.lock().extend(block.iter().map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16));
        }
        if total == 0 && !self.cancelled.load(Ordering::Relaxed) { Err("El archivo no tiene sonido".into()) } else { Ok(()) }
    }
}

struct Voice {
    id: u64,
    clip: Arc<Clip>,
    gain: f32,
    /// Muestras ya sumadas a la mezcla.
    at: usize,
    /// Muestras ya sumadas a lo que oye quien emite. Va por su cuenta: la salida
    /// tarda un momento en abrirse y no debe comerse el principio.
    heard: Option<usize>,
    /// Se apaga en el siguiente bloque, sin chasquido.
    stopping: bool,
}

struct Cached {
    path: String,
    modified: Option<SystemTime>,
    clip: Arc<Clip>,
}

#[derive(Default)]
pub struct Sounds {
    voices: Vec<Voice>,
    cache: HashMap<u64, Cached>,
    failed: Vec<u64>,
}

impl Sounds {
    /// Lo hace sonar desde el principio (si ya sonaba, vuelve a empezar).
    pub fn play(&mut self, sound: &Sound, heard: bool) {
        let modified = std::fs::metadata(&sound.path).and_then(|m| m.modified()).ok();
        let fresh = |c: &&Cached| c.path == sound.path && c.modified == modified && !c.clip.failed.load(Ordering::Acquire);
        let clip = match self.cache.get(&sound.id).filter(fresh) {
            Some(cached) => cached.clip.clone(),
            None => {
                let clip = Clip::load(sound.path.clone());
                self.cache.insert(sound.id, Cached { path: sound.path.clone(), modified, clip: clip.clone() });
                clip
            }
        };
        self.start(sound.id, clip, sound.volume, heard);
    }

    fn start(&mut self, id: u64, clip: Arc<Clip>, gain: f32, heard: bool) {
        self.stop(Some(id));
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Voice { id, clip, gain, at: 0, heard: heard.then_some(0), stopping: false });
    }

    /// Para un sonido, o todos (`None`).
    pub fn stop(&mut self, id: Option<u64>) {
        for voice in self.voices.iter_mut().filter(|v| id.is_none_or(|id| v.id == id)) {
            voice.stopping = true;
        }
    }

    pub fn set_volume(&mut self, id: u64, volume: f32) {
        for voice in self.voices.iter_mut().filter(|v| v.id == id) {
            voice.gain = volume;
        }
    }

    /// Olvida lo que ya no está en la lista.
    pub fn retain(&mut self, sounds: &[Sound]) {
        let listed = |id: u64| sounds.iter().any(|s| s.id == id);
        for voice in self.voices.iter_mut().filter(|v| !listed(v.id)) {
            voice.stopping = true;
        }
        self.cache.retain(|id, cached| {
            let keep = listed(*id);
            if !keep {
                cached.clip.cancelled.store(true, Ordering::Relaxed);
            }
            keep
        });
    }

    pub fn playing(&self) -> Vec<u64> {
        self.voices.iter().filter(|v| !v.stopping).map(|v| v.id).collect()
    }

    /// Los que no se han podido leer desde la última vez.
    pub fn take_failed(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.failed)
    }

    /// Alguno lo oye también quien emite.
    pub fn heard(&self) -> bool {
        self.voices.iter().any(|v| v.heard.is_some())
    }

    /// Suma un bloque a la mezcla y, si la salida ya suena, a `monitor`.
    pub fn mix_into(&mut self, mix: &mut [f32], mut monitor: Option<&mut [f32]>) {
        if self.voices.is_empty() {
            return;
        }
        for voice in &mut self.voices {
            // Antes que las muestras: si acaba entre medias, aún falta una vuelta.
            let done = voice.clip.done.load(Ordering::Acquire);
            let samples = voice.clip.samples.lock();
            let (gain, fade) = (voice.gain / 32768.0, voice.stopping);
            let add = |out: &mut [f32], at: &mut usize| {
                let from = (*at).min(samples.len());
                let frames = out.len() as f32;
                for (i, (out, s)) in out.iter_mut().zip(&samples[from..]).enumerate() {
                    let fade = if fade { 1.0 - i as f32 / frames } else { 1.0 };
                    *out += f32::from(*s) * gain * fade;
                }
                *at = (from + out.len()).min(samples.len());
            };
            add(mix, &mut voice.at);
            let heard_all = match (&mut voice.heard, monitor.as_deref_mut()) {
                (Some(at), Some(monitor)) => {
                    add(monitor, at);
                    *at >= samples.len()
                }
                _ => true,
            };
            // `stopping` marca también las que ya han acabado, para quitarlas.
            if done && voice.at >= samples.len() && heard_all {
                voice.stopping = true;
            }
        }
        let (cache, failed) = (&mut self.cache, &mut self.failed);
        self.voices.retain(|voice| {
            if !voice.stopping {
                return true;
            }
            if voice.clip.failed.load(Ordering::Acquire) {
                failed.push(voice.id);
            }
            // Los largos no se guardan; los que estaban a medias, tampoco.
            let long = !voice.clip.done.load(Ordering::Acquire) || voice.clip.samples.lock().len() > KEEP_SAMPLES;
            if long && cache.get(&voice.id).is_some_and(|c| Arc::ptr_eq(&c.clip, &voice.clip)) {
                voice.clip.cancelled.store(true, Ordering::Relaxed);
                cache.remove(&voice.id);
            }
            false
        });
    }
}

/// Bloques que sigue abierta la salida tras el último sonido (unos 3 s): el
/// siguiente suena al instante.
pub const LINGER_BLOCKS: u32 = SAMPLE_RATE * 3 / BLOCK_FRAMES as u32;

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(samples: Vec<i16>) -> Arc<Clip> {
        Arc::new(Clip { samples: Mutex::new(samples), done: AtomicBool::new(true), ..Default::default() })
    }

    /// WAV estéreo de 16 bits con un valor constante.
    fn wav(frames: u32, value: i16) -> Vec<u8> {
        let bytes = frames * 4;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + bytes).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        for v in [1u16, 2] {
            out.extend(v.to_le_bytes());
        }
        out.extend(SAMPLE_RATE.to_le_bytes());
        out.extend((SAMPLE_RATE * 4).to_le_bytes());
        for v in [4u16, 16] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend(bytes.to_le_bytes());
        for _ in 0..frames * 2 {
            out.extend(value.to_le_bytes());
        }
        out
    }

    #[test]
    fn a_file_is_decoded_mixed_and_kept_for_next_time() {
        let path = std::env::temp_dir().join(format!("signalframe-sound-{}.wav", std::process::id()));
        std::fs::write(&path, wav(4_800, 16_384)).unwrap();
        let sound = Sound { volume: 0.5, ..Sound::new(&path) };
        let mut sounds = Sounds::default();
        sounds.play(&sound, false);
        let clip = sounds.cache[&sound.id].clip.clone();
        // Con el equipo cargado, abrir el decodificador puede tardar varios segundos.
        for _ in 0..3_000 {
            if clip.done.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(clip.done.load(Ordering::Acquire), "la lectura no ha terminado");
        assert!(sounds.take_failed().is_empty(), "no se ha podido leer");
        assert_eq!(clip.samples.lock().len(), 9_600);
        let mut mix = vec![0f32; BLOCK_FRAMES * CHANNELS];
        sounds.mix_into(&mut mix, None);
        assert!(mix.iter().all(|s| (s - 0.25).abs() < 0.001), "{:?}", &mix[..4]);
        for _ in 0..4 {
            sounds.mix_into(&mut mix, None);
        }
        assert!(sounds.playing().is_empty(), "acaba solo");
        sounds.play(&sound, false);
        assert!(Arc::ptr_eq(&clip, &sounds.voices[0].clip), "no se decodifica otra vez");
        sounds.retain(&[]);
        assert!(sounds.cache.is_empty());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn what_cannot_be_read_is_reported_once() {
        let sound = Sound::new(std::path::Path::new("Z:/no/existe.mp3"));
        let mut sounds = Sounds::default();
        sounds.play(&sound, true);
        let mut mix = vec![0f32; BLOCK_FRAMES * CHANNELS];
        for _ in 0..500 {
            sounds.mix_into(&mut mix, None);
            if sounds.voices.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(sounds.take_failed(), [sound.id]);
        assert!(sounds.take_failed().is_empty());
    }

    #[test]
    fn stopping_fades_out_and_repeating_restarts() {
        let mut sounds = Sounds::default();
        let long = clip(vec![16_384; BLOCK_FRAMES * CHANNELS * 10]);
        sounds.start(1, long.clone(), 1.0, false);
        let mut mix = vec![0f32; BLOCK_FRAMES * CHANNELS];
        sounds.mix_into(&mut mix, None);
        sounds.start(1, long, 1.0, false);
        assert_eq!(sounds.playing(), [1], "uno solo, desde el principio");
        sounds.mix_into(&mut mix, None);
        assert_eq!(sounds.voices[0].at, mix.len());
        sounds.stop(None);
        mix.fill(0.0);
        sounds.mix_into(&mut mix, None);
        assert!(mix[0] > 0.49 && mix[mix.len() - 1] < 0.01, "sin chasquido");
        assert!(sounds.voices.is_empty());
    }

    #[test]
    fn the_streamer_hears_the_beginning_even_if_the_output_opens_late() {
        let mut sounds = Sounds::default();
        let block = BLOCK_FRAMES * CHANNELS;
        sounds.start(1, clip((0..block as i16 * 2).collect()), 1.0, true);
        let (mut mix, mut heard) = (vec![0f32; block], vec![0f32; block]);
        sounds.mix_into(&mut mix, None);
        sounds.mix_into(&mut mix, Some(&mut heard));
        assert!((heard[1] - 1.0 / 32768.0).abs() < 1e-6, "empieza por el principio");
        assert!(sounds.heard(), "espera a que acabe de oírse");
        sounds.mix_into(&mut mix, Some(&mut heard));
        assert!(sounds.voices.is_empty());
    }
}
