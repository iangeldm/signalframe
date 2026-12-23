// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Hilo de composición: un tick por frame. Primero se envían a la GPU los dos
//! lienzos y después se esperan y se entregan a los codificadores y al preview.

use super::*;
use super::super::compositor::{Layer, PendingRender};

/// Lo que se conserva de cada lienzo entre frames.
struct Canvases {
    comps: [Compositor; 2],
    outputs: [Option<PixelBuffer>; 2],
    /// La salida con las capas que sólo van a Twitch encima, y si es sólo para el
    /// preview (una prueba). Sin alerta a la vista, `None`.
    twitch_outputs: [Option<(PixelBuffer, bool)>; 2],
    scenes: [Option<RenderScene>; 2],
    outgoing: [Option<RenderScene>; 2],
    was_live: [bool; 2],
    last_twitch: [(bool, bool); 2],
    preview_dirty: [bool; 2],
    was_preview: [bool; 2],
    last_preview_size: [(u32, u32); 2],
    render_failures: u64,
}

/// Lo que vale para un tick concreto.
struct Frame<'a> {
    video: &'a VideoSettings,
    vertical: Option<(u32, u32)>,
    live: &'a enhanced_session::CanvasEncoders,
    preview_target: [bool; 2],
    is_live: [bool; 2],
    preview_size: [(u32, u32); 2],
    scene: &'a Arc<Scene>,
    transition: &'a Option<(Arc<Scene>, f32, TransitionKind)>,
    slots: &'a Arc<CaptureSlots>,
    slots_changed: bool,
    settings_changed: bool,
    transition_ended: bool,
    feeds_changed: [bool; 2],
    started: Option<Instant>,
    tick: Instant,
    index: u64,
    fps: u32,
    preview_limit: u32,
    eco: bool,
    profile: bool,
}

#[derive(Clone, Copy, Default)]
struct Timings {
    program: Duration,
    preview: Duration,
    submit: Duration,
}

/// Trabajo enviado a la GPU para un lienzo.
enum Submitted {
    None,
    Program {
        /// `None`: no se pudo enviar (cuenta como composición fallida).
        pending: Option<PendingRender>,
        fallback_layers: Option<Vec<Layer>>,
        wants_preview: bool,
    },
    PreviewOnly(PendingRender),
}

fn compositors(metal: GpuResources) -> [Compositor; 2] {
    let mut comps = [Compositor::new(metal.clone()), Compositor::new(metal)];
    let [main_comp, vertical_comp] = &mut comps;
    vertical_comp.share_images(main_comp);
    comps
}

impl Canvases {
    fn new(metal: GpuResources) -> Self {
        Self {
            comps: compositors(metal),
            outputs: [None, None],
            twitch_outputs: [None, None],
            scenes: [None, None],
            outgoing: [None, None],
            was_live: [false; 2],
            last_twitch: [(false, false); 2],
            preview_dirty: [false; 2],
            was_preview: [false; 2],
            last_preview_size: [(0, 0); 2],
            render_failures: 0,
        }
    }

    /// Tras perder la GPU: compositores nuevos y nada de la anterior.
    fn rebuild(&mut self, metal: GpuResources) {
        self.comps = compositors(metal);
        self.outputs = [None, None];
        self.twitch_outputs = [None, None];
        self.scenes = [None, None];
        self.outgoing = [None, None];
    }

    /// Sin nada que renderizar: suelta frames, imágenes y pools.
    fn release(&mut self) {
        self.outputs = [None, None];
        self.twitch_outputs = [None, None];
        self.comps[0].clear_images();
        self.scenes = [None, None];
        self.outgoing = [None, None];
        for comp in &mut self.comps {
            comp.release_unused_pools(false, false);
        }
    }

    fn retain_sources(
        &mut self,
        inner: &Inner,
        scene: &Scene,
        transition: &Option<(Arc<Scene>, f32, TransitionKind)>,
        is_live: [bool; 2],
        preview_target: [bool; 2],
    ) {
        let mut keep = HashMap::new();
        let sources = scene.sources.iter().chain(transition.iter().flat_map(|(from, _, _)| from.sources.iter()));
        for source in sources {
            let rasterized = matches!(source.kind, SourceKind::Image { .. } | SourceKind::Text { .. }
                | SourceKind::Chat(_) | SourceKind::ChatFeed(_) | SourceKind::Countdown(_)
                | SourceKind::TwitchAlerts(_));
            let visible = ((is_live[0] || preview_target[0]) && drawable(source, Canvas::Main))
                || ((is_live[1] || preview_target[1]) && drawable(source, Canvas::Vertical));
            *keep.entry(source.id).or_default() |= rasterized && visible;
        }
        let chat = inner.chat_highlight.lock().clone();
        let alert = inner.twitch_alert.lock().clone();
        for comp in &mut self.comps {
            comp.retain_sources(&keep, chat.clone());
            comp.set_twitch_alert(alert.clone());
        }
    }

    /// Fase 1: preparar y enviar (`commit`) ambos lienzos sin esperar, de modo
    /// que la GPU encadene el vertical detrás del principal sin huecos.
    fn submit(
        &mut self,
        frame: &Frame,
        wall_ms: u64,
        timings: &mut Timings,
        new_preview: &mut [Option<PixelBuffer>; 2],
    ) -> [Submitted; 2] {
        let &Frame {
            video, vertical, live, preview_target, is_live, preview_size, scene, transition, slots, slots_changed,
            settings_changed, transition_ended, feeds_changed, index: frame_index, fps, preview_limit, eco, profile, ..
        } = frame;
        let Timings { program, preview, .. } = timings;
        let mut submitted: [Submitted; 2] = [Submitted::None, Submitted::None];
    for canvas in Canvas::ALL {
        let i = ix(canvas);
        let encoder = &live[i];
        let wants_preview = preview_target[i];
        if self.was_live[i] != is_live[i] || self.was_preview[i] != wants_preview {
            self.comps[i].release_unused_pools(is_live[i], wants_preview);
        }
        if encoder.is_none() && !wants_preview {
            self.outputs[i] = None;
            self.twitch_outputs[i] = None;
            self.scenes[i] = None;
            self.outgoing[i] = None;
            continue;
        }
        let size = match (encoder, canvas) {
            (Some((_, size)), _) => *size,
            (None, Canvas::Main) => (video.width, video.height),
            (None, Canvas::Vertical) => match vertical {
                Some(size) => size,
                None => continue,
            },
        };
        let comp = &mut self.comps[i];
        comp.set_canvas(size.0, size.1);
        let refresh = slots_changed || self.scenes[i].as_ref().is_none_or(|s| s.size != size || !Arc::ptr_eq(&s.original, scene));
        if refresh {
            self.scenes[i] = Some(RenderScene::resolve(scene, canvas, size, slots));
        }
        let shown = self.scenes[i].as_mut().unwrap();
        let inputs_changed = shown.changed(wall_ms);
        let from = transition.as_ref().map(|(from, t, kind)| {
            if slots_changed || self.outgoing[i].as_ref().is_none_or(|s| s.size != size || !Arc::ptr_eq(&s.original, from)) {
                self.outgoing[i] = Some(RenderScene::resolve(from, canvas, size, slots));
            }
            (self.outgoing[i].as_ref().unwrap(), *t, *kind)
        });
        // Una grabación o un destino nuevo puede requerir una copia
        // limpia aunque la escena y sus píxeles sigan iguales.
        let routing = encoder.as_ref().map_or((false, false), |(encoders, _)| {
            (encoders.iter().any(|e| e.2), !encoders.is_empty() && encoders.iter().all(|e| e.2))
        });
        let twitch_only = routing.1 && from.is_none();
        let routing_changed = std::mem::replace(&mut self.last_twitch[i], routing) != routing;
        let rerender = routing_changed || inputs_changed || refresh || settings_changed || transition_ended || from.is_some()
            || self.was_live[i] != is_live[i] || (encoder.is_some() && self.outputs[i].is_none())
            || comp.has_fresh_images()
            || comp.animating() || comp.needs_chat_settle() || feeds_changed[i];
        let preview_changed = wants_preview && (!self.was_preview[i] || preview_size[i] != self.last_preview_size[i]);
        // No perder el último cambio si llegó entre dos ticks del
        // preview y la escena se queda quieta (también en vertical).
        self.preview_dirty[i] = wants_preview && (self.preview_dirty[i] || rerender || preview_changed);
        let wants_preview = self.preview_dirty[i] && (preview_changed || !eco || preview_tick(frame_index, fps, preview_limit));
        let variant = wants_preview && comp.needs_alert_variant(twitch_only);
        let rerender = rerender || variant;
        if (rerender && encoder.is_some()) || wants_preview {
            if encoder.is_some() {
                if rerender {
                    // VT retiene los frames en vuelo. Suelta nuestra referencia antes de
                    // pedir otro IOSurface para que el pool pueda volver a usarlo.
                    self.outputs[i] = None;
                    self.twitch_outputs[i] = None;
                    // Con una alerta de Twitch, el preview sale de la copia que la lleva.
                    let scaled = (wants_preview && !variant).then_some(preview_size[i]);
                    let enqueued = time_stage(profile, program, || {
                        submit_scene(comp, shown, from, wall_ms, Target::Program, scaled, twitch_only)
                    });
                    let (pending, fallback_layers) = match enqueued {
                        Some((pending, layers)) => (Some(pending), layers),
                        None => (None, None),
                    };
                    submitted[i] = Submitted::Program { pending, fallback_layers, wants_preview };
                } else if wants_preview && let Some(out) = shown_output(&self.twitch_outputs[i], &self.outputs[i]) {
                    let (w, h) = preview_size[i];
                    if super::super::compositor::direct_preview(out, w, h) {
                        new_preview[i] = Some(out.clone());
                        continue;
                    }
                    let layer = comp.full_layer(out.clone(), 1.0);
                    if let Some(pending) = time_stage(profile, preview, || {
                        comp.submit_frame(&[layer], Target::Preview(w, h), None)
                    }) {
                        submitted[i] = Submitted::PreviewOnly(pending);
                    }
                }
            } else {
                self.outputs[i] = None;
                self.twitch_outputs[i] = None;
                let target = Target::Preview(preview_size[i].0, preview_size[i].1);
                if let Some((pending, layers)) = time_stage(profile, preview, || {
                    submit_scene(comp, shown, from, wall_ms, target, None, false)
                }) {
                    if let Some(layers) = layers {
                        comp.recycle_layers(layers);
                    }
                    submitted[i] = Submitted::PreviewOnly(pending);
                }
            }
        }
    }
        submitted
    }

    /// Fase 2: esperar la finalización en la GPU y enviar las salidas a los codificadores.
    fn complete(
        &mut self,
        frame: &Frame,
        submitted: [Submitted; 2],
        timings: &mut Timings,
        new_preview: &mut [Option<PixelBuffer>; 2],
    ) {
        let &Frame { live, preview_size, started, tick, index: frame_index, fps, profile, .. } = frame;
        let Timings { program, preview, submit } = timings;
    // Los GOP empiezan en ticks que reciben todos los codificadores de
    // ambos lienzos (mcm de sus divisores): las calidades de Twitch
    // pueden repartirse entre los dos.
    let align = live.iter().flatten().flat_map(|(encoders, _)| encoders)
        .fold(1u64, |acc, (_, d, _)| lcm(acc, u64::from((*d).max(1))));
    // Fase 2: esperar la finalización en GPU y enviar las salidas a Media Foundation.
    for (canvas, sub) in Canvas::ALL.into_iter().zip(submitted) {
        let i = ix(canvas);
        let encoder = &live[i];
        let comp = &mut self.comps[i];
        match sub {
            Submitted::None => {}
            Submitted::Program { pending, fallback_layers, wants_preview } => {
                let completed = pending
                    .and_then(|pending| time_stage(profile, program, || comp.complete_render(pending)))
                    .or_else(|| {
                        fallback_layers.as_deref().and_then(|layers| {
                            time_stage(profile, program, || {
                                comp.render(layers, Target::Program).map(|f| (f, None))
                            })
                        })
                    });
                if let Some(layers) = fallback_layers {
                    comp.recycle_layers(layers);
                }
                if let Some((output, scaled)) = completed {
                    self.outputs[i] = Some(output);
                    new_preview[i] = scaled;
                } else {
                    self.render_failures += 1;
                    if self.render_failures.is_power_of_two() {
                        log::warn!("La composición del lienzo {canvas:?} falló ({} veces)", self.render_failures);
                    }
                }
                // Lo que sólo va a Twitch, encima de la salida común y en otro
                // buffer: los demás destinos y la grabación no lo reciben.
                let twitch = comp.take_twitch_layers();
                let for_twitch = encoder.as_ref().is_some_and(|(encoders, _)| encoders.iter().any(|e| e.2));
                if let (Some(twitch), Some(out)) = (twitch, &self.outputs[i])
                    && (wants_preview || (for_twitch && !twitch.preview_only))
                {
                    let mut layers = twitch.layers;
                    layers.insert(0, comp.full_layer(out.clone(), 1.0));
                    let scaled = wants_preview.then_some(preview_size[i]);
                    let variant = time_stage(profile, program, || {
                        comp.render_frame(&layers, Target::Program, scaled)
                    });
                    comp.recycle_alert_layers(layers);
                    if let Some((variant, scaled)) = variant {
                        self.twitch_outputs[i] = Some((variant, twitch.preview_only));
                        new_preview[i] = scaled.or(new_preview[i].take());
                    }
                }
                if wants_preview && new_preview[i].is_none() && let Some(out) = shown_output(&self.twitch_outputs[i], &self.outputs[i]) {
                    let (w, h) = preview_size[i];
                    new_preview[i] = time_stage(profile, preview, || comp.render_preview_from_output(out, w, h));
                }
            }
            Submitted::PreviewOnly(pending) => {
                new_preview[i] = time_stage(profile, preview, || {
                    comp.complete_render(pending).map(|(frame, _)| frame)
                });
            }
        }
        if let (Some((encoders, _)), Some(out), Some(started)) = (encoder, &self.outputs[i], started) {
            let pts = tick.saturating_duration_since(started).as_millis() as u64;
            let tick = FrameTick { index: frame_index, fps, align };
            let twitch = match &self.twitch_outputs[i] {
                Some((variant, false)) => variant,
                _ => out,
            };
            time_stage(profile, submit, || {
                for (encoder, divisor, for_twitch) in encoders {
                    let divisor = (*divisor).max(1) as u64;
                    if frame_index.is_multiple_of(divisor) {
                        let frame = if *for_twitch { twitch } else { out };
                        encoder.encode_at(frame, pts, 1000 * divisor / fps as u64, tick);
                    }
                }
            });
        }
    }
    }

    /// Lo que la interfaz lee del frame recién compuesto.
    fn publish(&mut self, inner: &Inner, frame: &Frame, new_preview: [Option<PixelBuffer>; 2]) {
        let &Frame { preview_target, is_live, preview_size, transition, transition_ended, .. } = frame;
        if transition_ended {
            for comp in &self.comps {
                comp.finish_transition();
            }
        }
        for (dirty, updated) in self.preview_dirty.iter_mut().zip(&new_preview) {
            if updated.is_some() {
                *dirty = false;
            }
        }
        let preview_removed = [0, 1].map(|i| self.was_preview[i] && !preview_target[i]);
        self.last_preview_size = preview_size;
        self.was_preview = preview_target;
        self.was_live = is_live;
        if transition.is_none() {
            self.outgoing = [None, None];
        }
        *inner.chat_rects.lock() = self.comps.each_ref().map(|comp| comp.chat_rect);
        let sizes_changed = self.comps.each_mut().map(Compositor::take_sizes_changed);
        if sizes_changed.contains(&true) {
            let mut merged: HashMap<u64, (f32, f32)> = HashMap::new();
            for comp in self.comps.iter().rev() {
                merged.extend(comp.native_sizes.iter().map(|(k, v)| (*k, *v)));
            }
            let mut sizes = inner.native_sizes.lock();
            if *sizes != merged {
                *sizes = merged;
            }
        }
        if preview_removed.contains(&true) || new_preview.iter().any(Option::is_some) {
            let mut stored = inner.preview.lock();
            for ((slot, preview), removed) in stored.iter_mut().zip(new_preview).zip(preview_removed) {
                if removed || preview.is_some() {
                    *slot = preview;
                }
            }
            drop(stored);
            let _ = inner.preview_tx.try_send(());
        }
    }
}

pub(super) fn compositor_loop(weak: Weak<Inner>, adapt_tx: crossbeam_channel::Sender<()>) {
    // Cada frame tiene plazo: sin QoS interactiva el `sleep` hasta el siguiente
    // tick despierta ~2 ms tarde por la holgura de temporizadores del sistema.
    platform::process::set_thread_qos(platform::process::ThreadQos::UserInteractive);
    // Prepara los pipelines una vez, antes de poner en marcha el reloj.
    // El vertical comparte Direct3D y sólo reserva sus buffers cuando se usa.
    let metal = loop {
        let Some(inner) = weak.upgrade() else { return };
        if !inner.running.load(Ordering::Relaxed) {
            return;
        }
        if let Some(metal) = platform::autoreleasepool(|_| GpuResources::prepare()) {
            break metal;
        }
        *inner.renderer.lock() = Renderer::Failed;
        drop(inner);
        std::thread::sleep(Duration::from_millis(500));
    };
    let mut canvases = Canvases::new(metal);
    if let Some(inner) = weak.upgrade() {
        *inner.renderer.lock() = canvases.comps[0].renderer();
    }
    let mut next = Instant::now();
    let mut last_started = None;
    let mut live_activity = None;
    let mut previous_tick = None;
    let mut frame_index = 0u64;
    let mut last_version = 0u64;
    let mut last_slots = Arc::<CaptureSlots>::default();
    let mut last_poke_ns = 0u64;
    let mut fps_window = Instant::now();
    let mut fps_frames = 0u32;
    let mut next_adapt = Instant::now();
    let profile = super::super::frame_timings_enabled();

    loop {
        let Some(inner) = weak.upgrade() else { break };
        if !inner.running.load(Ordering::Relaxed) {
            break;
        }
        // Dispositivo perdido (TDR, controlador actualizado): todo lo de la GPU
        // vieja es inútil. Se preparan otra vez los recursos y se rehacen las
        // capturas, que copian a texturas del dispositivo nuevo. Los
        // codificadores se rehacen solos al fallar su sesión.
        if canvases.comps[0].device_lost() {
            log::warn!("Se perdió el dispositivo de la GPU: se vuelve a preparar");
            *inner.renderer.lock() = Renderer::Pending;
            let Some(metal) = platform::autoreleasepool(|_| GpuResources::prepare()) else {
                *inner.renderer.lock() = Renderer::Failed;
                drop(inner);
                std::thread::sleep(Duration::from_millis(500));
                continue;
            };
            canvases.rebuild(metal);
            *inner.renderer.lock() = canvases.comps[0].renderer();
            last_version = 0;
            *inner.preview.lock() = [None, None];
            let old: Vec<_> = inner.captures.lock().drain().map(|(_, entry)| entry).collect();
            platform::process::spawn_detached("signalframe-close-capture", move || drop(old));
            inner.sync_captures();
            continue;
        }
        let begin = profile.then(Instant::now);
        let video = inner.video.lock().clone();
        let vertical = *inner.vertical.lock();
        let session = inner.render_session.lock().clone();
        let live = session.as_ref().map_or(&[None, None], |s| &s.encoders);
        let started = session.as_ref().map(|s| s.started);
        let any_live = live.iter().any(Option::is_some);
        let keep_display = any_live
            && last_slots.iter().any(|(key, _)| matches!(key, CaptureKey::Display { .. } | CaptureKey::Window(_)));
        if any_live != live_activity.is_some()
            || live_activity.as_ref().is_some_and(|a: &LiveActivity| a.keeps_display != keep_display)
        {
            // La nueva antes de soltar la anterior: el sistema no ve un hueco.
            let next = platform::autoreleasepool(|_| any_live.then(|| LiveActivity::start(keep_display)));
            live_activity = next;
        }
        let now_ns = super::super::sys::now_ns();
        let preview_enabled =
            now_ns.saturating_sub(inner.preview_seen_ns.load(Ordering::Relaxed)) < PREVIEW_STALE_NS;
        if !preview_enabled && now_ns.saturating_sub(last_poke_ns) >= PREVIEW_POKE_NS {
            // Nadie está pintando el preview. Se avisa de vez en cuando: si la ventana
            // vuelve a ser visible, pintará, marcará `preview_seen` y se reanuda.
            last_poke_ns = now_ns;
            let _ = inner.preview_tx.try_send(());
        }
        inner.consuming.store(any_live || preview_enabled, Ordering::Relaxed);

        if !any_live && !preview_enabled {
            // Nada que renderizar: ventana oculta y sin emisión.
            if canvases.was_live.contains(&true) || canvases.was_preview.contains(&true) {
                canvases.release();
                *inner.preview.lock() = [None, None];
                last_slots = Arc::default();
            }
            canvases.was_preview = [false; 2];
            canvases.was_live = [false; 2];
            drop(inner);
            std::thread::sleep(Duration::from_millis(100));
            next = Instant::now();
            previous_tick = None;
            continue;
        }

        // Con un juego a pantalla completa la GPU es suya: el preview va al mínimo aunque no haya modo ahorro.
        let gaming = inner.gaming.load(Ordering::Relaxed);
        let eco = video.eco_preview || gaming;
        let preview_limit = if gaming {
            GAMING_FPS
        } else if inner.preview_background.load(Ordering::Relaxed) {
            BACKGROUND_FPS
        } else {
            ECO_FPS
        };
        let fps = if any_live || !eco { video.fps } else { video.fps.min(preview_limit) }.max(1);
        let interval = Duration::from_nanos(1_000_000_000 / fps as u64);
        let now = Instant::now();
        if started.is_some() && started != last_started {
            next = now;
            previous_tick = None;
            frame_index = 0;
            fps_window = now;
            fps_frames = 0;
        }
        last_started = started;
        if next > now {
            drop(inner);
            std::thread::sleep(next - now);
            continue;
        }
        let (index, tick, following) = super::super::sys::video_ticks(now, fps);
        next = following;
        if started.is_some_and(|start| tick < start) {
            continue;
        }
        let skipped = match previous_tick.replace((fps, index)) {
            Some((old_fps, last)) if old_fps == fps => index.saturating_sub(last + 1),
            _ => 0,
        };
        if skipped > 0 {
            inner.frames_lagged.fetch_add(skipped, Ordering::Relaxed);
        }
        frame_index += skipped;

        let (transition, transition_ended) = inner.transition_progress();
        if transition_ended {
            // Ya no hacen falta las capturas de la escena saliente.
            inner.sync_captures();
        }
        let version = inner.scene_version.load(Ordering::Acquire);
        let scene = inner.scene.lock().clone();
        let slots = inner.capture_slots.lock().clone();
        let slots_changed = !Arc::ptr_eq(&last_slots, &slots);
        last_slots = slots;
        for (key, slot) in last_slots.iter() {
            if !matches!(key, CaptureKey::Browser(_)) {
                slot.raw.present_through(tick + interval / 2);
            }
        }
        // El vertical sólo se puede ver si existe; si no queda ninguno, el principal.
        let mut preview_target = *inner.preview_canvases.lock();
        preview_target[ix(Canvas::Vertical)] &= vertical.is_some() || live[1].is_some();
        if preview_target == [false; 2] {
            preview_target[ix(Canvas::Main)] = true;
        }
        let preview_target = preview_target.map(|wanted| wanted && preview_enabled);
        let is_live = live.each_ref().map(Option::is_some);
        let settings_changed = version != last_version;
        last_version = version;
        canvases.comps.iter_mut().for_each(|comp| comp.set_clock(tick));
        if settings_changed || transition_ended || canvases.was_live != is_live || canvases.was_preview != preview_target {
            canvases.retain_sources(&inner, &scene, &transition, is_live, preview_target);
        }
        canvases.comps[0].poll_images();
        canvases.comps[0].trim_hidden(tick);
        let chat_messages = inner.chat_messages.lock().clone();
        let feeds_changed = canvases.comps.each_mut().map(|comp| comp.update_feeds(&chat_messages, any_live));
        let preview_size = *inner.preview_size.lock();
        let mut new_preview: [Option<PixelBuffer>; 2] = [None, None];

        let frame = Frame {
            video: &video,
            preview_limit,
            eco,
            vertical,
            live,
            preview_target,
            is_live,
            preview_size,
            scene: &scene,
            transition: &transition,
            slots: &last_slots,
            slots_changed,
            settings_changed,
            transition_ended,
            feeds_changed,
            started,
            tick,
            index: frame_index,
            fps,
            profile,
        };
        let mut timings = Timings::default();
        // Sin este pool, los objetos autoliberados de un frame (y con ellos los
        // buffers que referencian) se acumularían para siempre en este hilo.
        platform::autoreleasepool(|_| {
            let wall_ms = crate::config::now_ms();
            let submitted = canvases.submit(&frame, wall_ms, &mut timings, &mut new_preview);
            canvases.complete(&frame, submitted, &mut timings, &mut new_preview);
        });
        canvases.publish(&inner, &frame, new_preview);

        frame_index += 1;
        fps_frames += 1;
        let elapsed = fps_window.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let fps_now = fps_frames as f32 / elapsed.as_secs_f32();
            inner.render_fps_x100.store((fps_now * 100.0) as u32, Ordering::Relaxed);
            fps_window = Instant::now();
            fps_frames = 0;
        }
        let now = Instant::now();
        if any_live && now >= next_adapt {
            next_adapt = now + ADAPT_INTERVAL;
            let _ = adapt_tx.try_send(());
        }
        if let Some(begin) = begin {
            let end = Instant::now();
            let total = end.saturating_duration_since(begin);
            let Timings { program, preview, submit } = timings;
            let other = total.saturating_sub(program).saturating_sub(preview).saturating_sub(submit);
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            log::info!(
                "frame live={is_live:?} saltados={skipped} programa={:.2} preview={:.2} envío_vt={:.2} otros={:.2} total={:.2} margen={:.2} ms",
                ms(program),
                ms(preview),
                ms(submit),
                ms(other),
                ms(total),
                ms(interval) - ms(end.saturating_duration_since(tick)),
            );
        }
    }
}
