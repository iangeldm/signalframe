// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
use super::*;

#[core::prelude::v1::test]
fn formats_remaining_time() {
    assert_eq!(CountdownFormat::Auto.format(65), "01:05");
    assert_eq!(CountdownFormat::Auto.format(3723), "1:02:03");
    assert_eq!(CountdownFormat::HoursMinutesSeconds.format(65), "00:01:05");
    assert_eq!(CountdownFormat::MinutesSeconds.format(3723), "62:03");
    assert_eq!(CountdownFormat::Seconds.format(3723), "3723");
}

#[core::prelude::v1::test]
fn start_pause_resume_and_finish() {
    let mut c = Countdown { duration_secs: 10, ..Countdown::default() };
    assert_eq!(c.display_text(0), "00:10");
    c.start(1_000);
    assert!(c.is_running(1_000));
    // Redondeo hacia arriba: a 9,5 s restantes se muestra 10.
    assert_eq!(c.remaining_secs(1_500), 10);
    assert_eq!(c.display_text(2_000), "00:09");
    c.pause(4_000);
    assert_eq!(c.state, CountdownState::Paused { remaining_ms: 7_000 });
    assert_eq!(c.display_text(60_000), "00:07", "en pausa no avanza");
    c.toggle(100_000);
    assert_eq!(c.state, CountdownState::Running { ends_at_ms: 107_000 });
    assert!(c.is_finished(107_000));
    assert!(!c.is_running(107_000));
    assert_eq!(c.display_text(200_000), "00:00");
    c.style.end_text = "¡Empezamos!".into();
    assert_eq!(c.display_text(200_000), "¡Empezamos!");
    // Terminada, «iniciar» vuelve a empezar desde la duración completa.
    c.toggle(300_000);
    assert_eq!(c.state, CountdownState::Running { ends_at_ms: 310_000 });
    c.reset();
    assert_eq!(c.display_text(400_000), "00:10");
}

#[core::prelude::v1::test]
fn prefix_and_layout_texts() {
    let mut c = Countdown { duration_secs: 3600, ..Countdown::default() };
    c.style.prefix = "Empezamos en".into();
    assert_eq!(c.display_text(0), "Empezamos en 1:00:00", "el espacio se añade solo");
    c.style.prefix = "Empezamos en ".into();
    assert_eq!(c.display_text(0), "Empezamos en 1:00:00");
    assert_eq!(c.layout_texts(), vec!["Empezamos en 1:00:00".to_string()]);
    c.style.end_text = "¡Ya!".into();
    assert_eq!(c.layout_texts().len(), 2);
}

#[core::prelude::v1::test]
fn old_countdowns_load_with_defaults() {
    let kind: SourceKind = serde_json::from_str(r#"{"Countdown":{"duration_secs":90}}"#).unwrap();
    let SourceKind::Countdown(c) = kind else { panic!("no es una cuenta atrás") };
    assert_eq!(c.duration_secs, 90);
    assert_eq!(c.state, CountdownState::Stopped);
    assert_eq!(c.style, CountdownStyle::default());
    assert!(c.auto_start && c.auto_reset, "activadas por defecto");
}

#[core::prelude::v1::test]
fn on_shown_follows_auto_options() {
    let paused = CountdownState::Paused { remaining_ms: 4_000 };
    let shown = |auto_start, auto_reset| {
        let mut c = Countdown { duration_secs: 10, state: paused, auto_start, auto_reset, ..Countdown::default() };
        c.on_shown(1_000);
        c.state
    };
    assert_eq!(shown(true, true), CountdownState::Running { ends_at_ms: 11_000 }, "desde el principio");
    assert_eq!(shown(true, false), CountdownState::Running { ends_at_ms: 5_000 }, "reanuda");
    assert_eq!(shown(false, true), CountdownState::Stopped);
    assert_eq!(shown(false, false), paused);
}

#[core::prelude::v1::test]
fn normalize_sanitizes_non_finite_values_and_duplicate_ids() {
    let mut cfg = Config::default();
    let dup_id = cfg.scenes[0].id;
    let mut s2 = Scene::new("Segunda");
    s2.id = dup_id;
    let mut src = Source::new("Texto", SourceKind::Text { text: "x".into(), size: f32::NAN, rgb: 0 }, (1920, 1080));
    src.id = dup_id;
    src.x = f32::INFINITY;
    src.w = f32::NEG_INFINITY;
    src.opacity = f32::NAN;
    s2.sources.push(src);
    cfg.scenes.push(s2);
    cfg.audio.mic_volume = f32::NAN;
    cfg.normalize();

    assert_ne!(cfg.scenes[0].id, cfg.scenes[1].id);
    assert_ne!(cfg.scenes[1].id, cfg.scenes[1].sources[0].id);
    assert!(cfg.scenes[1].sources[0].x.is_finite());
    assert!(cfg.scenes[1].sources[0].w >= 1.0 && cfg.scenes[1].sources[0].w.is_finite());
    assert_eq!(cfg.scenes[1].sources[0].opacity, 1.0);
    assert_eq!(cfg.audio.mic_volume, 1.0);
}

#[core::prelude::v1::test]
fn save_seq_ignores_stale_background_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    use_test_dir(dir.path().to_path_buf());
    let mut old = Config::default();
    old.scenes[0].name = "Antigua".into();
    let old_seq = next_save_seq();

    let mut newer = old.clone();
    newer.scenes[0].name = "Nueva".into();
    newer.save().unwrap();

    // El hilo en segundo plano termina más tarde con `old_seq`: no debe pisar `newer`.
    old.save_seq(old_seq).unwrap();
    let loaded = Config::load();
    assert_eq!(loaded.scenes[0].name, "Nueva");
}
