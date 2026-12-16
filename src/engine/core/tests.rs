// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Pruebas del motor.

use super::*;

#[test]
#[cfg_attr(no_hw_encoder, ignore = "necesita un codificador por hardware")]
fn recording_quality_uses_dedicated_high_bitrate_encoder_and_releases_cleanly() {
    use crate::config::{RecordCodec, RecordQuality};
    let files = tempfile::tempdir().unwrap();
    for (codec, expected_kind) in [
        (RecordCodec::Hevc, EncoderKind::HevcHardware),
        (RecordCodec::H264, EncoderKind::H264Hardware),
    ] {
        let mut cfg = Config::default();
        cfg.audio.mic_enabled = false;
        cfg.audio.system_enabled = false;
        cfg.video.width = 1280;
        cfg.video.height = 720;
        cfg.video.fps = 30;
        cfg.output.video_bitrate_kbps = 2500;
        cfg.output.record_dir = files.path().to_str().unwrap().to_owned();
        cfg.output.record_quality = RecordQuality::High;
        cfg.output.record_codec = codec;

        let (engine, _preview) = Engine::new(&cfg);
        let path = engine.start_record(&cfg).unwrap();
        {
            let guard = engine.inner.session.lock();
            let session = guard.as_ref().unwrap();
            assert!(session.pipelines[0].is_none(), "no crea pipeline de emisión sólo por grabar");
            let rec = session.recording.as_ref().expect("codificador dedicado de grabación");
            assert_eq!(rec.kind, expected_kind);
            assert_eq!(rec.info.hevc, codec == RecordCodec::Hevc);
            assert_eq!(rec.info.video_kbps, RecordQuality::High.bitrate_kbps(1280, 720, 30).unwrap());
            assert!(rec.info.video_kbps > cfg.output.video_bitrate_kbps);
            assert!(rec.governor.is_none(), "el bitrate dinámico de red no debe degradar la grabación");
        }
        let stats = engine.stats();
        assert!(stats.encoders.iter().any(|e| e.detail.as_deref() == Some("Grabación") && e.kind == expected_kind));
        let until = Instant::now() + Duration::from_secs(5);
        while engine.stats().frames_encoded < 2 {
            assert!(Instant::now() < until, "la grabación no produjo dos fotogramas a tiempo");
            std::thread::sleep(Duration::from_millis(3));
        }
        engine.stop_record();
        engine.wait_for_outputs();
        assert!(engine.inner.session.lock().is_none(), "al parar la grabación se suelta la sesión");
        assert!(engine.stats().record_error.is_none());
        assert!(path.metadata().unwrap().len() > 0);
        engine.shutdown();
    }
}

#[test]
#[ignore = "50 ciclos con codificación de hardware, MP4 y RTMP local"]
fn repeated_publications_release_native_sessions() {
    use crate::config::Platform;
    let files = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.audio.mic_enabled = false;
    cfg.audio.system_enabled = false;
    cfg.output.record_dir = files.path().to_str().unwrap().to_owned();
    let mut destination = Destination::new(Platform::Custom);
    destination.key = "selftest".into();
    destination.enabled = true;
    cfg.destinations = vec![destination];
    let (engine, _preview) = Engine::new(&cfg);
    for _ in 0..50 {
        let (port, received) = fake_server();
        cfg.destinations[0].server = format!("rtmp://127.0.0.1:{port}/live");
        let recording = engine.start_record(&cfg).unwrap();
        engine.start_stream(&cfg).unwrap();
        let (encoder, hub) = {
            let guard = engine.inner.session.lock();
            let pipeline = guard.as_ref().unwrap().pipelines[0].as_ref().unwrap();
            (Arc::downgrade(&pipeline.encoder), Arc::downgrade(&pipeline.hub))
        };
        let mut media = [false; 2];
        let deadline = Instant::now() + Duration::from_secs(5);
        while !media.iter().all(|seen| *seen) {
            let m = received.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap();
            if m.payload.get(1) == Some(&1) {
                media[0] |= m.type_id == 9;
                media[1] |= m.type_id == 8;
            }
        }
        engine.stop_stream();
        engine.stop_record();
        engine.wait_for_outputs();
        assert!(engine.stats().record_error.is_none());
        assert!(recording.metadata().unwrap().len() > 0);
        // El compositor puede conservar el último snapshot hasta su siguiente tick.
        let deadline = Instant::now() + Duration::from_secs(2);
        while encoder.strong_count() != 0 || hub.strong_count() != 0 {
            assert!(Instant::now() < deadline, "la sesión detenida aún retiene el codificador o sus salidas");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    engine.shutdown();
}

#[test]
fn eco_preview_follows_the_program_grid() {
    for fps in crate::config::FRAME_RATES {
        let ticks = (0..u64::from(fps)).filter(|&i| preview_tick(i, fps, 30)).collect::<Vec<_>>();
        assert_eq!(ticks.len(), fps.min(30) as usize);
        assert!(ticks.windows(2).all(|pair| pair[1] - pair[0] <= 2));
    }
}

#[test]
fn masks_sleep_only_when_all_views_are_covered() {
    let size = (128, 72);
    let mut scene = Scene::new("Cámara");
    let mut camera = Source::new("Cámara", SourceKind::Camera { device_id: "1".into() }, size);
    camera.effects.remove_background = true;
    camera.set_layout(Canvas::Vertical, camera.layout(Canvas::Main));
    let mut cover = Source::new("Fondo", SourceKind::Color { rgb: 0 }, size);
    let mut hidden = cover.layout(Canvas::Main);
    hidden.visible = false;
    cover.set_layout(Canvas::Vertical, hidden);
    scene.sources.extend([camera, cover]);
    let mask = Arc::<MaskedSlot>::default();
    let slot = CaptureSlot { raw: Arc::default(), mask: Some(mask.clone()) };
    let slots = HashMap::from([(CaptureKey::Camera("1".into()), slot)]);
    let mut scene = Arc::new(scene);
    let covered = RenderScene::resolve(&scene, Canvas::Main, size, &slots);
    assert!(!mask.needed());
    let vertical = RenderScene::resolve(&scene, Canvas::Vertical, size, &slots);
    assert!(mask.needed());
    Arc::make_mut(&mut scene).sources.pop();
    let revealed = RenderScene::resolve(&scene, Canvas::Main, size, &slots);
    drop(vertical);
    assert!(mask.needed());
    drop(revealed);
    assert!(!mask.needed());
    drop(covered);
}

#[test]
fn only_visible_inputs_and_completed_masks_invalidate_each_canvas() {
    use super::super::sys::{BufferPool, ColorMatrix};
    use platform::buffer::PIXEL_BGRA;

    let size = (1280, 720);
    let mut scene = Scene::new("Captura compartida");
    let mut raw = Source::new("Original", SourceKind::Window { window_id: 1, title: String::new() }, size);
    let mut masked = Source::new("Recortada", raw.kind.clone(), size);
    let mut hidden = raw.layout(Canvas::Main);
    hidden.visible = false;
    raw.set_layout(Canvas::Vertical, hidden);
    masked.effects.remove_background = true;
    masked.set_layout(Canvas::Vertical, masked.layout(Canvas::Main));
    masked.visible = false;
    scene.sources.extend([raw, masked]);
    let scene = Arc::new(scene);
    let raw = Arc::<FrameSlot>::default();
    let mask = Arc::<MaskedSlot>::default();
    let slots = HashMap::from([(CaptureKey::Window(1), CaptureSlot { raw: raw.clone(), mask: Some(mask.clone()) })]);
    let mut main = RenderScene::resolve(&scene, Canvas::Main, size, &slots);
    let mut vertical = RenderScene::resolve(&scene, Canvas::Vertical, size, &slots);
    assert_eq!(raw.video_users.load(Ordering::Relaxed), 2);
    let frame = BufferPool::new(16, 16, PIXEL_BGRA, ColorMatrix::Bt709).unwrap().next().unwrap();
    raw.publish(frame.clone());
    assert!(main.changed(0) && vertical.changed(0), "hasta la primera máscara ambos usan el original");
    assert!(!main.changed(0) && !vertical.changed(0));
    mask.publish(frame.clone(), frame.clone());
    assert!(!main.changed(0) && vertical.changed(0));
    raw.publish(frame.clone());
    assert!(main.changed(0) && !vertical.changed(0));
    mask.publish(frame.clone(), frame);
    assert!(!main.changed(0) && vertical.changed(0));
    drop(main);
    assert_eq!(raw.video_users.load(Ordering::Relaxed), 1);
    drop(vertical);
    assert_eq!(raw.video_users.load(Ordering::Relaxed), 0);
}

#[test]
fn covered_capture_only_invalidates_on_resize_and_resumes_on_reveal() {
    use super::super::sys::{BufferPool, ColorMatrix};
    use platform::buffer::PIXEL_BGRA;

    let size = (128, 72);
    let mut scene = Scene::new("Cartela sobre vídeo");
    scene.sources.push(Source::new("Vídeo", SourceKind::Window { window_id: 1, title: String::new() }, size));
    scene.sources.push(Source::new("Cartela", SourceKind::Color { rgb: 0 }, size));
    let raw = Arc::<FrameSlot>::default();
    let slots = HashMap::from([(CaptureKey::Window(1), CaptureSlot { raw: raw.clone(), mask: None })]);
    let mut scene = Arc::new(scene);
    let mut render = RenderScene::resolve(&scene, Canvas::Main, size, &slots);
    let frame = |w| BufferPool::new(w, 16, PIXEL_BGRA, ColorMatrix::Bt709).unwrap().next().unwrap();
    assert_eq!(raw.video_users.load(Ordering::Relaxed), 0);
    raw.publish(frame(16));
    assert!(render.changed(0));
    raw.publish(frame(16));
    assert!(!render.changed(0));
    raw.publish(frame(24));
    assert!(render.changed(0), "el editor recibe los cambios de tamaño");
    Arc::make_mut(&mut scene).sources[1].opacity = 0.99;
    let mut render = RenderScene::resolve(&scene, Canvas::Main, size, &slots);
    assert!(render.changed(0));
    raw.publish(frame(24));
    assert!(render.changed(0), "la transparencia vuelve a mostrar la captura");
    assert_eq!(raw.video_users.load(Ordering::Relaxed), 1);
}

#[test]
fn frame_grid_recovers_after_a_stall_without_losing_phase() {
    for fps in [24, 30, 60] {
        let (_, _, start) = super::super::sys::video_ticks(Instant::now(), fps);
        let (idx, current, next) = super::super::sys::video_ticks(start, fps);
        assert_eq!(current, start);
        assert_eq!(super::super::sys::video_ticks(next - Duration::from_nanos(1), fps).0, idx);
        let hour = Duration::from_secs(3600);
        assert_eq!(super::super::sys::video_ticks(start + hour, fps), (idx + 3600 * u64::from(fps), start + hour, next + hour));
    }
}

mod governor_tests {
    use super::{ADAPT_INTERVAL, Governor, QueueSample};
    use std::collections::VecDeque;
    use std::time::{Duration, Instant};

    fn sample(fill: f32, overflows: u64, video_bytes: u64) -> QueueSample {
        QueueSample { id: 1, fill, overflows, video_bytes }
    }

    #[test]
    fn lowers_on_sustained_backlog_and_recovers_slowly() {
        let start = Instant::now();
        let mut g = Governor::new(6000, 1);
        let mut step = |tick, fill, overflows, bytes, current| {
            g.step(&[sample(fill, overflows, bytes)], current, start + ADAPT_INTERVAL * tick)
        };
        assert_eq!(step(0, 0.0, 0, 0, 6000), None);
        assert_eq!(step(1, 0.3, 0, 100_000, 6000), None, "tolera una ráfaga");
        assert_eq!(step(2, 0.4, 0, 225_000, 6000), Some(3600), "90 % de los 4000 kbps enviados");
        assert_eq!(step(3, 0.6, 1, 225_000, 3600), None, "no baja dos veces seguidas");
        assert_eq!(step(4, 0.8, 2, 225_000, 3600), Some(1800));
        assert_eq!(step(8, 0.4, 2, 500_000, 1800), None, "ya está vaciándose");
        let mut current = 1800;
        let mut raises = Vec::new();
        for tick in 9..200 {
            if let Some(next) = step(tick, 0.0, 2, 500_000, current) {
                raises.push((tick, next));
                current = next;
            }
        }
        assert_eq!(raises[0], (49, 2400));
        assert_eq!(raises[1], (69, 3000));
        assert_eq!(current, 6000);
    }

    #[test]
    fn one_slow_destination_does_not_lower_the_others() {
        let start = Instant::now();
        let mut g = Governor::new(10_000, 1);
        let at = |tick| start + ADAPT_INTERVAL * tick;
        let slow = |fill, overflows| QueueSample { id: 1, fill, overflows, video_bytes: 0 };
        let healthy = |bytes| QueueSample { id: 2, fill: 0.0, overflows: 0, video_bytes: bytes };
        let mut current = 10_000;
        for tick in 0..120u32 {
            let fill = (0.2 + tick as f32 * 0.05).min(1.0);
            if let Some(next) = g.step(&[slow(fill, u64::from(tick / 4)), healthy(u64::from(tick) * 300_000)], current, at(tick)) {
                current = next;
            }
        }
        assert_eq!(current, 10_000, "un servidor lento no debe rebajar al resto");
        // Si todos se saturan (la subida no da abasto), sí baja.
        let both = |tick: u32| [slow(0.6, u64::from(tick)), QueueSample { id: 2, fill: 0.6, overflows: u64::from(tick), video_bytes: 0 }];
        let lowered = (120..130).find_map(|tick| g.step(&both(tick), current, at(tick)));
        assert!(lowered.is_some_and(|kbps| kbps < 10_000));
    }

    #[test]
    fn ignores_offline_destinations_and_respects_floor() {
        let start = Instant::now();
        let mut g = Governor::new(2000, 1);
        let mut current = 2000;
        for i in 0..16 {
            current = g.step(&[sample(0.9, i, 0)], current, start + ADAPT_INTERVAL * i as u32).unwrap_or(current);
        }
        assert_eq!(current, 500);
        for i in 16..100 {
            assert_eq!(g.step(&[], current, start + ADAPT_INTERVAL * i), None);
        }
    }

    #[test]
    fn handles_an_uplink_drop_with_three_tracks() {
        for (fps, uplink_kbps) in [(30, 4000), (60, 2000), (60, 4000), (60, 8000), (60, 16000)] {
            simulate_uplink(fps, uplink_kbps);
        }
    }

    // Cola FIFO con tres calidades y AAC. Limita la lectura durante 5 s y
    // cuenta los bytes de vídeo al terminar cada paquete, como el emisor RTMP.
    fn simulate_uplink(track_fps: u32, uplink_kbps: u32) {
        let start = Instant::now();
        let mut governor = Governor::new(12000, 3);
        let mut current = 12000;
        let mut queue = VecDeque::<(u64, u64)>::new();
        let mut sent_video = 0u64;
        let mut lost = 0;
        let mut peak = 0;
        let mut lowest = current;
        let mut recovered_peak = 0;
        // Tres pistas de vídeo: la cola de la conexión multipista es tres veces la de una.
        const CAPACITY: usize = super::super::super::output::QUEUE_CAPACITY * 3;
        for ms in 0..9000u32 {
            for (fps, share) in [(track_fps, 65), (track_fps, 25), (track_fps, 10), (47, 0)] {
                if (ms + 1) * fps / 1000 == ms * fps / 1000 { continue; }
                let bytes = if share == 0 { 160000 / 8 / fps } else { current * 1000 * share / 100 / 8 / fps };
                if queue.len() == CAPACITY { lost += 1; } else { queue.push_back((bytes as u64, if share == 0 { 0 } else { bytes as u64 })); }
            }
            let mut budget = if (1000..6000).contains(&ms) { u64::from(uplink_kbps) / 8 } else { 2000 };
            while let Some((bytes, video)) = queue.front_mut() {
                let n = budget.min(*bytes);
                budget -= n;
                *bytes -= n;
                if *bytes == 0 {
                    sent_video += *video;
                    queue.pop_front();
                }
                if budget == 0 { break; }
            }
            peak = peak.max(queue.len());
            if ms >= 8000 { recovered_peak = recovered_peak.max(queue.len()); }
            if ms % 250 == 0 {
                let input = sample(queue.len() as f32 / CAPACITY as f32, lost, sent_video);
                if let Some(next) = governor.step(&[input], current, start + Duration::from_millis(ms as u64)) {
                    current = next;
                    lowest = lowest.min(current);
                }
            }
        }
        println!("{track_fps} fps, subida {uplink_kbps} kbps: cola {peak}/{CAPACITY}, descartes {lost}, bitrate mínimo {lowest}");
        assert_eq!(lost, 0);
        if uplink_kbps < 12000 {
            assert!(lowest < uplink_kbps);
        } else {
            assert_eq!(lowest, 12000, "un enlace sano conserva la calidad configurada");
        }
        assert!(recovered_peak <= 4, "tras recuperarse el enlace sólo queda la ráfaga de un frame");
    }
}

#[test]
fn live_keeps_captures_of_other_scenes_open() {
    let mut cfg = Config::default();
    cfg.audio.mic_enabled = false;
    cfg.audio.system_enabled = false;
    let window = |id| Source::new("Ventana", SourceKind::Window { window_id: id, title: String::new() }, (1920, 1080));
    let mut hidden = window(3);
    hidden.visible = false;
    let mut other = Scene::new("Otra");
    other.sources = vec![window(2), hidden, Source::new("Fondo", SourceKind::Color { rgb: 0 }, (1920, 1080))];
    cfg.scenes[0].sources.push(window(1));
    cfg.scenes.push(other);
    let (engine, _preview) = Engine::new(&cfg);
    let open = || {
        let mut keys: Vec<_> = engine.inner.captures.lock().keys().cloned().collect();
        keys.sort_by_key(|k| format!("{k:?}"));
        keys
    };
    engine.set_scene(&cfg.scenes[0]);
    assert_eq!(open(), [CaptureKey::Window(1)]);
    // En directo también la de la otra escena (no la oculta); al terminar se cierra.
    *engine.inner.stream_started.lock() = Some(Instant::now());
    engine.set_scenes(&cfg.scenes);
    engine.set_scene(&cfg.scenes[0]);
    assert_eq!(open(), [CaptureKey::Window(1), CaptureKey::Window(2)]);
    let standby = |id| engine.inner.captures.lock()[&CaptureKey::Window(id)].slot.standby.load(Ordering::Relaxed);
    assert!(!standby(1) && standby(2));
    engine.set_scene(&cfg.scenes[1]);
    assert_eq!(open(), [CaptureKey::Window(1), CaptureKey::Window(2)]);
    assert!(!standby(2), "la nueva escena se acelera al entrar");
    engine.stop_stream();
    // Con plazo: si el compositor no avanza, la prueba falla en vez de colgarse.
    let deadline = Instant::now() + Duration::from_secs(10);
    while engine.in_transition() {
        assert!(Instant::now() < deadline, "la transición no termina");
        std::thread::sleep(Duration::from_millis(10));
    }
    engine.inner.sync_captures();
    assert_eq!(open(), [CaptureKey::Window(2)]);
    engine.shutdown();
}
