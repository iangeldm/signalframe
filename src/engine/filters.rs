//! Cadena de filtros de audio configurable de cada entrada del mezclador.
//!
//! Se procesa en el hilo de audio, en bloques de hasta 1024 muestras y sin
//! reservar memoria. Una entrada sin filtros no pasa por aquí.

use super::audio::SAMPLE_RATE;
use super::voice::{Biquad, Compressor, db_to_gain, time_coef};
use crate::config::{AudioFilter, FilterSlot};
use nnnoiseless::DenoiseState;
use std::collections::VecDeque;

type Frame = [f32; 2];

fn level(frame: &Frame) -> f32 {
    frame[0].abs().max(frame[1].abs())
}

/// Supresión de ruido RNNoise, en mono: la voz de un micro es una sola.
struct Denoiser {
    state: Box<DenoiseState<'static>>,
    input: [f32; DenoiseState::FRAME_SIZE],
    /// Bloque anterior sin tocar: la red devuelve cada bloque uno más tarde.
    dry: [f32; DenoiseState::FRAME_SIZE],
    output: [f32; DenoiseState::FRAME_SIZE],
    pos: usize,
}

impl Denoiser {
    fn new() -> Self {
        let zeros = [0.0; DenoiseState::FRAME_SIZE];
        Self { state: DenoiseState::new(), input: zeros, dry: zeros, output: zeros, pos: 0 }
    }

    fn process(&mut self, frames: &mut [Frame], amount: f32) {
        // La red trabaja con muestras en la escala de 16 bits.
        const SCALE: f32 = 32768.0;
        for frame in frames {
            let mono = (frame[0] + frame[1]) * 0.5;
            *frame = [self.output[self.pos]; 2];
            self.input[self.pos] = mono * SCALE;
            self.pos += 1;
            if self.pos == DenoiseState::FRAME_SIZE {
                self.pos = 0;
                self.state.process_frame(&mut self.output, &self.input);
                for (out, dry) in self.output.iter_mut().zip(&self.dry) {
                    *out = (dry + (*out - dry) * amount) / SCALE;
                }
                self.dry = self.input;
            }
        }
    }
}

/// Puerta de ruido y expansor: atenúan lo que queda por debajo del umbral.
#[derive(Default)]
struct Gate {
    open: bool,
    /// Nivel de entrada: sube al instante y baja despacio.
    envelope: f32,
    gain: f32,
    held: f32,
}

/// Lo que hace un filtro entre un bloque y el siguiente.
enum State {
    Stateless,
    Biquads([Biquad; 3]),
    Denoise(Box<Denoiser>),
    Gate(Gate),
    Compressor(Compressor),
    /// Paso alto que aísla las eses y su reducción.
    DeEsser(Biquad, Compressor),
    Limiter { gain: f32 },
    Delay(VecDeque<Frame>),
}

struct Stage {
    filter: AudioFilter,
    state: State,
}

fn eq(low: f32, mid: f32, high: f32) -> [Biquad; 3] {
    [Biquad::low_shelf(250.0, low), Biquad::peaking(1_500.0, 0.7, mid), Biquad::high_shelf(5_000.0, high)]
}

impl Stage {
    fn new(filter: AudioFilter) -> Self {
        let state = match filter {
            AudioFilter::Gain { .. } | AudioFilter::Mono | AudioFilter::InvertPolarity => State::Stateless,
            AudioFilter::HighPass { hz } => State::Biquads([Biquad::high_pass(hz.into()), Biquad::flat(), Biquad::flat()]),
            AudioFilter::LowPass { hz } => State::Biquads([Biquad::low_pass(hz.into()), Biquad::flat(), Biquad::flat()]),
            AudioFilter::Equalizer { low_db, mid_db, high_db } => State::Biquads(eq(low_db, mid_db, high_db)),
            AudioFilter::NoiseSuppression { .. } => State::Denoise(Box::new(Denoiser::new())),
            AudioFilter::Gate { .. } | AudioFilter::Expander { .. } => State::Gate(Gate::default()),
            AudioFilter::Compressor { threshold_db, ratio, attack_ms, release_ms, makeup_db } => {
                State::Compressor(Compressor::with(threshold_db, ratio, attack_ms, release_ms, makeup_db))
            }
            AudioFilter::DeEsser { threshold_db } => {
                State::DeEsser(Biquad::high_pass(5_500.0), Compressor::with(threshold_db, 5.0, 1.0, 60.0, 0.0))
            }
            AudioFilter::Limiter { .. } => State::Limiter { gain: 1.0 },
            AudioFilter::Delay { .. } => State::Delay(VecDeque::new()),
        };
        Self { filter, state }
    }

    /// Cambia los ajustes sin perder el estado (si no, mover un control en
    /// directo daría chasquidos). `false` si es otro tipo de filtro.
    fn retune(&mut self, filter: AudioFilter) -> bool {
        if std::mem::discriminant(&self.filter) != std::mem::discriminant(&filter) {
            return false;
        }
        if self.filter == filter {
            return true;
        }
        self.filter = filter;
        let fresh = Self::new(filter).state;
        match (&mut self.state, fresh) {
            (State::Biquads(old), State::Biquads(new)) => old.iter_mut().zip(new).for_each(|(o, n)| o.retune(n)),
            (State::Compressor(old), State::Compressor(new)) => old.retune(new),
            (State::DeEsser(_, old), State::DeEsser(_, new)) => old.retune(new),
            _ => {}
        }
        true
    }

    fn process(&mut self, frames: &mut [Frame]) {
        match (&mut self.state, self.filter) {
            (_, AudioFilter::Gain { db }) => {
                let gain = db_to_gain(db);
                frames.iter_mut().flatten().for_each(|x| *x *= gain);
            }
            (_, AudioFilter::Mono) => frames.iter_mut().for_each(|f| *f = [(f[0] + f[1]) * 0.5; 2]),
            (_, AudioFilter::InvertPolarity) => frames.iter_mut().flatten().for_each(|x| *x = -*x),
            (State::Biquads(filters), _) => {
                for filter in filters.iter_mut().filter(|f| !f.is_flat()) {
                    frames.iter_mut().for_each(|f| filter.process(f));
                }
            }
            (State::Denoise(denoiser), AudioFilter::NoiseSuppression { amount }) => {
                denoiser.process(frames, amount / 100.0);
            }
            (State::Gate(gate), AudioFilter::Gate { open_db, close_db, hold_ms, release_ms }) => {
                let (open, close) = (db_to_gain(open_db), db_to_gain(close_db));
                let hold = hold_ms * 0.001 * SAMPLE_RATE as f32;
                let (attack, release, fall) = (time_coef(3.0), time_coef(release_ms), time_coef(20.0));
                for frame in frames {
                    gate.envelope = level(frame).max(gate.envelope * fall);
                    if gate.envelope >= open {
                        gate.open = true;
                        gate.held = 0.0;
                    } else if gate.open && gate.envelope < close {
                        gate.held += 1.0;
                        gate.open = gate.held < hold;
                    } else {
                        gate.held = 0.0;
                    }
                    let target = if gate.open { 1.0 } else { 0.0 };
                    let coef = if gate.open { attack } else { release };
                    gate.gain = target + (gate.gain - target) * coef;
                    if gate.gain < 1e-5 {
                        gate.gain = 0.0;
                    }
                    frame.iter_mut().for_each(|x| *x *= gate.gain);
                }
            }
            (State::Gate(gate), AudioFilter::Expander { threshold_db, ratio, release_ms }) => {
                let threshold = db_to_gain(threshold_db);
                let (attack, release, fall) = (time_coef(3.0), time_coef(release_ms), time_coef(20.0));
                for frame in frames {
                    gate.envelope = level(frame).max(gate.envelope * fall);
                    // Por encima del umbral no hacen falta logaritmos.
                    let target = if gate.envelope >= threshold {
                        1.0
                    } else {
                        let under = threshold_db - 20.0 * gate.envelope.max(1e-6).log10();
                        db_to_gain(-(under * (ratio - 1.0)).min(60.0))
                    };
                    let coef = if target > gate.gain { attack } else { release };
                    gate.gain = target + (gate.gain - target) * coef;
                    frame.iter_mut().for_each(|x| *x *= gate.gain);
                }
            }
            (State::Compressor(compressor), _) => frames.iter_mut().for_each(|f| compressor.process(f)),
            (State::DeEsser(split, compressor), _) => {
                // Las eses sólo se miden en los agudos; la bajada es de toda la señal.
                // Separar bandas restando deja pasar la ese por el desfase del filtro.
                for frame in frames {
                    let mut high = *frame;
                    split.process(&mut high);
                    let gain = compressor.gain(level(&high));
                    frame.iter_mut().for_each(|x| *x *= gain);
                }
            }
            (State::Limiter { gain }, AudioFilter::Limiter { ceiling_db, release_ms }) => {
                let (ceiling, release) = (db_to_gain(ceiling_db), time_coef(release_ms));
                for frame in frames {
                    let needed = ceiling / level(frame).max(ceiling);
                    *gain = needed.min(1.0 + (*gain - 1.0) * release);
                    frame.iter_mut().for_each(|x| *x *= *gain);
                }
            }
            (State::Delay(line), AudioFilter::Delay { ms }) => {
                let len = (ms * 0.001 * SAMPLE_RATE as f32) as usize;
                // Al cambiar el retardo se añade silencio o se descarta lo más antiguo.
                while line.len() > len {
                    line.pop_front();
                }
                while line.len() < len {
                    line.push_front([0.0; 2]);
                }
                if len > 0 {
                    for frame in frames {
                        line.push_back(*frame);
                        *frame = line.pop_front().unwrap_or_default();
                    }
                }
            }
            _ => {}
        }
    }
}

/// Los filtros activos de una entrada.
#[derive(Default)]
pub struct FilterChain {
    stages: Vec<Stage>,
}

impl FilterChain {
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }

    /// Aplica la lista: los filtros que siguen en su sitio conservan su estado.
    pub fn configure(&mut self, slots: &[FilterSlot]) {
        let wanted: Vec<AudioFilter> = slots.iter().filter(|s| s.enabled).map(|s| s.filter).collect();
        self.stages.truncate(wanted.len());
        for (ix, filter) in wanted.into_iter().enumerate() {
            match self.stages.get_mut(ix) {
                Some(stage) => {
                    if !stage.retune(filter) {
                        *stage = Stage::new(filter);
                    }
                }
                None => self.stages.push(Stage::new(filter)),
            }
        }
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            *stage = Stage::new(stage.filter);
        }
    }

    pub fn process(&mut self, frames: &mut [Frame]) {
        for stage in &mut self.stages {
            stage.process(frames);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::FilterPreset;

    const RATE: usize = SAMPLE_RATE as usize;

    fn sine(freq: f32, amp: f32, frames: usize) -> Vec<Frame> {
        (0..frames).map(|i| [amp * (std::f32::consts::TAU * freq * i as f32 / SAMPLE_RATE as f32).sin(); 2]).collect()
    }

    fn rms(frames: &[Frame]) -> f32 {
        (frames.iter().map(|f| f[0] * f[0]).sum::<f32>() / frames.len() as f32).sqrt()
    }

    fn run(filter: AudioFilter, mut audio: Vec<Frame>) -> Vec<Frame> {
        let mut chain = FilterChain::default();
        chain.configure(&[filter.into()]);
        audio.chunks_mut(1024).for_each(|block| chain.process(block));
        audio
    }

    fn change_db(filter: AudioFilter, freq: f32, amp: f32) -> f32 {
        let input = sine(freq, amp, RATE);
        let before = rms(&input[RATE / 2..]);
        20.0 * (rms(&run(filter, input)[RATE / 2..]).max(1e-9) / before).log10()
    }

    #[test]
    fn each_filter_does_what_it_says() {
        let gate = AudioFilter::Gate { open_db: -40.0, close_db: -46.0, hold_ms: 100.0, release_ms: 50.0 };
        assert!(change_db(gate, 300.0, 0.001) < -60.0, "el ruido no pasa la puerta");
        assert!(change_db(gate, 300.0, 0.3).abs() < 0.2, "la voz pasa intacta");
        let expander = AudioFilter::Expander { threshold_db: -40.0, ratio: 2.0, release_ms: 50.0 };
        let soft = change_db(expander, 300.0, 0.00316);
        assert!((-13.0..-8.0).contains(&soft), "10 dB por debajo con 2:1 baja otros 10: {soft}");
        assert!(change_db(expander, 300.0, 0.3).abs() < 0.2);
        let eq = AudioFilter::Equalizer { low_db: 6.0, mid_db: 0.0, high_db: -6.0 };
        assert!((change_db(eq, 60.0, 0.1) - 6.0).abs() < 0.6);
        assert!((change_db(eq, 12_000.0, 0.1) + 6.0).abs() < 0.6);
        assert!(change_db(AudioFilter::LowPass { hz: 4_000.0 }, 12_000.0, 0.1) < -15.0);
        assert!((change_db(AudioFilter::Gain { db: 6.0 }, 440.0, 0.1) - 6.0).abs() < 0.05);
        let deesser = AudioFilter::DeEsser { threshold_db: -30.0 };
        assert!(change_db(deesser, 8_000.0, 0.3) < -8.0, "la ese baja");
        assert!(change_db(deesser, 300.0, 0.3).abs() < 0.3, "el resto de la voz no");
    }

    #[test]
    fn limiter_never_passes_its_ceiling() {
        let out = run(AudioFilter::Limiter { ceiling_db: -6.0, release_ms: 60.0 }, sine(200.0, 2.0, RATE));
        let peak = out.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
        assert!(peak <= db_to_gain(-6.0) + 1e-4, "{peak}");
    }

    #[test]
    fn delay_is_exact_and_can_be_changed_live() {
        let mut chain = FilterChain::default();
        chain.configure(&[AudioFilter::Delay { ms: 10.0 }.into()]);
        let mut audio: Vec<Frame> = (0..2_000).map(|i| [i as f32; 2]).collect();
        chain.process(&mut audio);
        assert_eq!((audio[479][0], audio[480][0], audio[1_000][0]), (0.0, 0.0, 520.0));
        chain.configure(&[AudioFilter::Delay { ms: 0.0 }.into()]);
        let mut audio = vec![[7.0; 2]; 4];
        chain.process(&mut audio);
        assert_eq!(audio, vec![[7.0; 2]; 4]);
    }

    /// Un ventilador (ruido constante, sobre todo grave): RNNoise lo baja mucho.
    /// Con ruido blanco puro, que no se da en una habitación, tarda más.
    #[test]
    fn noise_suppression_removes_steady_noise() {
        let (mut seed, mut low) = (1u32, 0.0);
        let noise: Vec<Frame> = (0..RATE * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                low += ((seed >> 16) as f32 / 65_536.0 * 0.2 - 0.1 - low) * 0.05;
                [low; 2]
            })
            .collect();
        let before = rms(&noise[RATE * 2..]);
        let after = rms(&run(AudioFilter::NoiseSuppression { amount: 100.0 }, noise.clone())[RATE * 2..]);
        assert!(after < before * 0.05, "{before} → {after}");
        let dry = run(AudioFilter::NoiseSuppression { amount: 0.0 }, noise.clone());
        assert!((rms(&dry[RATE * 2..]) - before).abs() < before * 0.05, "al 0 % no cambia");
    }

    #[test]
    fn moving_a_control_keeps_the_state_and_presets_are_stable() {
        let mut chain = FilterChain::default();
        chain.configure(&[AudioFilter::HighPass { hz: 80.0 }.into()]);
        let mut audio = sine(300.0, 0.5, 4_096);
        let (a, b) = audio.split_at_mut(2_048);
        chain.process(a);
        chain.configure(&[AudioFilter::HighPass { hz: 90.0 }.into()]);
        chain.process(b);
        let jump = audio.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0f32, f32::max);
        assert!(jump < 0.05, "sin chasquido: {jump}");
        for preset in FilterPreset::ALL {
            let mut chain = FilterChain::default();
            chain.configure(&preset.filters());
            let mut audio = sine(250.0, 1.0, RATE);
            audio.chunks_mut(1024).for_each(|block| chain.process(block));
            assert!(audio.iter().flatten().all(|x| x.is_finite() && x.abs() <= 0.72), "{preset:?}");
        }
    }

    /// Coste de la cadena más pesada. `cargo test --release filters_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn filters_cost() {
        let mut chain = FilterChain::default();
        chain.configure(&FilterPreset::Broadcast.filters());
        let mut audio = sine(250.0, 0.4, RATE * 20);
        let start = std::time::Instant::now();
        audio.chunks_mut(1024).for_each(|block| chain.process(block));
        println!("Voz de radio: {:.3} % de un núcleo", start.elapsed().as_secs_f64() / 20.0 * 100.0);
    }
}
