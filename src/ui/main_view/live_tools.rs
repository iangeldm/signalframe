//! Herramientas del directo: entradas de audio adicionales y aviso de micro silenciado.

use super::*;
use crate::config::{ExtraAudio, ExtraAudioKind};

/// Pico del micro silenciado (≈ −26 dB) a partir del cual cuenta como hablar.
const TALKING_PEAK: f32 = 0.05;
/// Segundos seguidos hablando en silencio antes de avisar.
const TALKING_SECS: u32 = 3;

/// Estado de las herramientas del directo. No se guarda.
#[derive(Default)]
pub struct LiveTools {
    talking_secs: u32,
    /// Se está hablando con el micro silenciado.
    pub talking_muted: bool,
    /// Entradas de audio adicionales que reciben señal.
    pub extras_live: Vec<u64>,
    /// Volumen de cada entrada adicional.
    pub(super) extra_sliders: HashMap<u64, (Entity<SliderState>, Subscription)>,
}

impl MainView {
    // ----- entradas de audio adicionales -----

    pub fn add_extra_audio(&mut self, name: String, kind: ExtraAudioKind, cx: &mut Context<Self>) {
        if !self.config.audio.extras.iter().any(|e| e.kind == kind) {
            self.config.audio.extras.push(ExtraAudio::new(name, kind));
            self.extras_changed(cx);
        }
    }

    pub fn remove_extra_audio(&mut self, id: u64, cx: &mut Context<Self>) {
        self.config.audio.extras.retain(|e| e.id != id);
        self.extras_changed(cx);
    }

    pub(super) fn extras_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_extra_sliders(cx);
        self.audio_changed(cx);
    }

    pub(super) fn sync_extra_sliders(&mut self, cx: &mut Context<Self>) {
        let extras: Vec<(u64, f32)> = self.config.audio.extras.iter().map(|e| (e.id, e.volume)).collect();
        self.tools.extra_sliders.retain(|id, _| extras.iter().any(|(e, _)| e == id));
        for (id, volume) in extras {
            if self.tools.extra_sliders.contains_key(&id) {
                continue;
            }
            let slider = cx.new(|_| SliderState::new().min(0.).max(1.5).step(0.01).default_value(volume));
            let sub = cx.subscribe(&slider, move |this: &mut Self, _, event: &SliderEvent, cx| {
                let (value, done) = match event {
                    SliderEvent::Change(v) => (v.start(), false),
                    SliderEvent::Release(v) => (v.start(), true),
                };
                if let Some(extra) = this.config.audio.extras.iter_mut().find(|e| e.id == id) {
                    extra.volume = value;
                }
                if done { this.audio_changed(cx) } else { this.audio_volume_dragging(cx) }
            });
            self.tools.extra_sliders.insert(id, (slider, sub));
        }
    }

    // ----- cada segundo -----

    /// Devuelve si ha cambiado algo que se vea.
    pub(super) fn tick_tools(&mut self) -> bool {
        let mut changed = false;
        changed |= self.tick_silent_mic();
        let live: Vec<u64> = match self.config.audio.extras.is_empty() {
            true => Vec::new(),
            false => self.engine.extra_levels().into_iter().filter(|(_, _, live)| *live).map(|(id, ..)| id).collect(),
        };
        if live != self.tools.extras_live {
            self.tools.extras_live = live;
            changed = true;
        }
        changed
    }

    fn tick_silent_mic(&mut self) -> bool {
        let audio = &self.config.audio;
        let watching = self.is_live() && audio.mic_enabled && audio.mic_muted;
        let talking = watching && self.engine.take_silent_mic_peak() > TALKING_PEAK;
        self.tools.talking_secs = match (watching, talking) {
            (false, _) => 0,
            (_, true) => (self.tools.talking_secs + 1).min(TALKING_SECS * 2),
            (_, false) => self.tools.talking_secs.saturating_sub(1),
        };
        // Con margen, para que el aviso no parpadee entre palabras.
        let shown = if self.tools.talking_muted { self.tools.talking_secs > 0 } else { self.tools.talking_secs >= TALKING_SECS };
        std::mem::replace(&mut self.tools.talking_muted, shown) != shown
    }
}
