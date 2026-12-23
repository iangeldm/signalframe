// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.

#[test]
fn youtube_live_page_is_the_connected_channel() {
    assert_eq!(Platform::YouTube.live_page(), Some("https://studio.youtube.com/"), "sin sesión, ningún canal fijo");
    let mut account = YouTubeAccount {
        channel_id: "UCcanal".into(),
        title: "Canal".into(),
        access_token: String::new(),
        refresh_token: String::new(),
    };
    assert_eq!(account.live_page().as_deref(), Some("https://studio.youtube.com/channel/UCcanal/livestreaming"));
    account.channel_id.clear();
    assert_eq!(account.live_page(), None);
}

#[test]
fn stream_keys_are_encrypted_on_disk_and_old_profiles_still_load() {
    let mut dest = Destination::new(Platform::Custom);
    dest.key = "clave-secreta".into();
    let mut json = serde_json::to_value(&dest).unwrap();
    assert!(json["key"].as_str().unwrap().starts_with("dpapi:"));
    assert_eq!(serde_json::from_value::<Destination>(json.clone()).unwrap().key, "clave-secreta");
    json["key"] = "en-claro".into();
    assert_eq!(serde_json::from_value::<Destination>(json).unwrap().key, "en-claro");
}

#[test]
fn store_tokens_only_reports_real_changes() {
    let mut account = TwitchAccount {
        user_id: "1".into(),
        login: "canal".into(),
        display_name: "Canal".into(),
        access_token: "a".into(),
        refresh_token: "r".into(),
    };
    assert!(!account.store_tokens("a".into(), "r".into()), "los mismos tokens no obligan a guardar");
    assert!(account.store_tokens("a2".into(), "r".into()));
    assert_eq!((account.access_token.as_str(), account.refresh_token.as_str()), ("a2", "r"));
    assert!(account.store_tokens("a2".into(), "r2".into()), "basta con que cambie uno");
    assert_eq!(account.refresh_token, "r2");
}

#[test]
fn stream_bitrate_respects_every_active_destination() {
    let mut config = Config::default();
    config.output.video_bitrate_kbps = 10_000;
    config.vertical.enabled = true;
    for d in &mut config.destinations {
        d.enabled = matches!(d.platform, Platform::YouTube | Platform::X);
        (d.server, d.key) = ("rtmps://servidor/app".into(), "clave".into());
    }
    assert_eq!(config.stream_bitrate(Canvas::Main), 10_000);
    config.destinations.iter_mut().find(|d| d.platform == Platform::Kick).unwrap().enabled = true;
    assert_eq!(config.stream_bitrate(Canvas::Main), 8_000);
    assert_eq!(config.stream_bitrate(Canvas::Vertical), config.vertical.bitrate_kbps, "cada lienzo, los suyos");
}

#[test]
fn twitch_test_mode_key() {
    let mut d = Destination::new(Platform::Twitch);
    d.key = " live_abc ".into();
    assert_eq!(d.for_stream().key, " live_abc ", "sin modo prueba no cambia");
    d.bandwidth_test = true;
    assert_eq!(d.for_stream().key, "live_abc?bandwidthtest=true");
    d.key = "live_abc?foo=1".into();
    assert_eq!(d.for_stream().key, "live_abc?foo=1&bandwidthtest=true");
    d.key = "live_abc?bandwidthtest=true".into();
    assert_eq!(d.for_stream().key, "live_abc?bandwidthtest=true", "no se duplica");
    let mut k = Destination::new(Platform::Kick);
    k.key = "x".into();
    k.bandwidth_test = true;
    assert_eq!(k.for_stream().key, "x", "sólo existe en Twitch");
}
use super::*;

#[test]
fn hex_colors() {
    assert_eq!(parse_hex_color("#FF8800"), Some(0xFF8800));
    assert_eq!(parse_hex_color("abc"), Some(0xAABBCC));
    assert_eq!(parse_hex_color("fff"), Some(0xFFFFFF));
    assert_eq!(parse_hex_color(" #0f0 "), Some(0x00FF00));
    assert_eq!(parse_hex_color("#12345"), None);
    assert_eq!(parse_hex_color("zzzzzz"), None);
    assert_eq!(parse_hex_color(""), None);
    assert_eq!(parse_hex_color("+ab"), None, "un signo no es un color");
    assert_eq!(parse_hex_color("+abcde"), None);
}

#[test]
fn chat_sources_with_the_old_defaults_take_the_new_ones() {
    let mut cfg = Config::default();
    cfg.vertical.enabled = true;
    let (main, vertical) = ((1920.0, 1080.0), (1080.0, 1920.0));
    let old = |source: &mut Source| {
        source.kind = SourceKind::Chat(ChatOverlayStyle { size: 34.0, ..Default::default() });
        source.set_geometry(Canvas::Main, old_chat_rect(main.0, main.1), Crop::default());
        source.set_geometry(Canvas::Vertical, old_chat_rect(vertical.0, vertical.1), Crop::default());
    };
    let mut untouched = cfg.new_source("Chat", SourceKind::Chat(Default::default()));
    old(&mut untouched);
    let mut moved = untouched.clone();
    moved.x += 10.0;
    cfg.scenes[0].sources = vec![untouched, moved];
    cfg.normalize();
    let [default, custom] = &cfg.scenes[0].sources[..] else { panic!() };
    let rect = |l: Layout| (l.x, l.y, l.w, l.h);
    assert_eq!(rect(default.layout(Canvas::Main)), chat_rect(main.0, main.1));
    assert_eq!(rect(default.layout(Canvas::Vertical)), chat_rect(vertical.0, vertical.1));
    assert_eq!(default.layout(Canvas::Main).w, 960.0, "la mitad del ancho");
    let v = default.layout(Canvas::Vertical);
    assert_eq!((v.x + v.w / 2.0, v.y + v.h / 2.0), (540.0, 960.0), "centrada en vertical");
    // Movida a mano en horizontal: se respeta; en vertical seguía por defecto.
    assert_eq!(custom.x, old_chat_rect(main.0, main.1).0 + 10.0);
    assert_eq!(rect(custom.layout(Canvas::Vertical)), chat_rect(vertical.0, vertical.1));
    assert!(cfg.scenes[0].sources.iter().all(|s| s.kind == SourceKind::Chat(ChatOverlayStyle::default())));
}

#[test]
fn chat_highlight_style_loads_from_older_profiles() {
    let kind: SourceKind = serde_json::from_str(r#"{"Chat":{"size":40.0}}"#).unwrap();
    assert_eq!(kind, SourceKind::Chat(ChatOverlayStyle::default()));
}

const FULL_HD: (f32, f32) = (1920.0, 1080.0);

#[test]
fn video_source_defaults_to_looping_with_sound() {
    let kind: SourceKind = serde_json::from_str(r#"{"Video":{"path":"/clip.mp4"}}"#).unwrap();
    assert_eq!(kind, SourceKind::Video { path: "/clip.mp4".into(), looping: true, muted: false });
    assert_eq!(kind.type_label(), "Vídeo");
    let camera: SourceKind = serde_json::from_str(r#"{"Camera":{"device_id":"1"}}"#).unwrap();
    assert_eq!(camera.type_label(), "Dispositivo de vídeo", "también son capturadoras");
    assert!(kind.supports_crop());
}

#[test]
fn unreadable_config_is_kept_aside_before_defaults_overwrite_it() {
    let dir = tempfile::tempdir().unwrap();
    use_test_dir(dir.path().to_path_buf());
    let path = Config::path();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // P. ej. un campo que cambió de tipo entre versiones.
    let broken = br#"{"destinations":[{"id":1,"platform":"Desconocida"}]}"#;
    std::fs::write(&path, broken).unwrap();
    let config = Config::load();
    assert_eq!(config.scenes.len(), 1, "arranca con la configuración por defecto");
    config.save().unwrap();
    let backups: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains("unreadable"))
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read(backups[0].path()).unwrap(), broken);
}

#[test]
fn crop_is_clamped_to_the_image() {
    let crop = Crop { left: -5.0, top: 10.4, right: 5000.0, bottom: 1200.0 }.clamped(FULL_HD);
    assert_eq!(crop, Crop { left: 0.0, top: 10.0, right: 1912.0, bottom: 1062.0 });
    assert_eq!(crop.visible(FULL_HD), (MIN_VISIBLE, MIN_VISIBLE));
}

#[test]
fn crop_uv_covers_the_visible_region() {
    let crop = Crop { left: 480.0, top: 270.0, right: 480.0, bottom: 0.0 };
    assert_eq!(crop.uv(FULL_HD), [0.25, 0.25, 0.75, 1.0]);
    assert_eq!(Crop::default().uv(FULL_HD), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn recrop_keeps_scale_and_position() {
    // Pantalla 1920×1080 dibujada a la mitad en (100, 100).
    let rect = (100.0, 100.0, 960.0, 540.0);
    let crop = Crop { left: 200.0, top: 100.0, right: 0.0, bottom: 0.0 };
    assert_eq!(Crop::default().recrop_rect(crop, rect, FULL_HD), (200.0, 150.0, 860.0, 490.0));
    // Deshacer el recorte devuelve la caja original.
    assert_eq!(crop.recrop_rect(Crop::default(), (200.0, 150.0, 860.0, 490.0), FULL_HD), rect);
}

#[test]
fn recrop_ignores_letterboxing_of_the_box() {
    // Caja más ancha que la imagen: el contenido (16:9) va centrado con barras.
    let rect = (0.0, 0.0, 1920.0, 540.0);
    let crop = Crop { right: 960.0, ..Crop::default() };
    assert_eq!(Crop::default().recrop_rect(crop, rect, FULL_HD), (480.0, 0.0, 480.0, 540.0));
}

#[test]
fn set_crop_without_native_size_only_stores_it() {
    let mut source = Source::new("Cámara", SourceKind::Camera { device_id: String::new() }, (1920, 1080));
    let rect = source.rect();
    source.set_crop(Crop { left: 10.6, top: -3.0, ..Crop::default() }, None);
    assert_eq!(source.rect(), rect);
    assert_eq!(source.crop, Crop { left: 11.0, ..Crop::default() });
}

#[test]
fn sources_move_onto_the_place_of_another() {
    let mut scene = Scene::new("Escena");
    scene.sources = (1..=4)
        .map(|id| {
            let mut s = Source::new("Color", SourceKind::Color { rgb: 0 }, (1920, 1080));
            s.id = id;
            s
        })
        .collect();
    let order = |scene: &Scene| scene.sources.iter().map(|s| s.id).collect::<Vec<_>>();
    // De detrás hacia delante: queda justo delante de la de destino.
    assert!(scene.move_source(1, 3));
    assert_eq!(order(&scene), [2, 3, 1, 4]);
    // De delante hacia detrás: queda justo detrás.
    assert!(scene.move_source(4, 2));
    assert_eq!(order(&scene), [4, 2, 3, 1]);
    assert!(!scene.move_source(3, 3));
    assert!(!scene.move_source(9, 3));
    assert_eq!(order(&scene), [4, 2, 3, 1]);
}

#[test]
fn screen_sources_follow_their_display_uuid() {
    let screen = |display_id, uuid: Option<&str>| {
        let kind = SourceKind::Display { display_id, show_cursor: true, uuid: uuid.map(Into::into) };
        Source::new("Pantalla", kind, (1920, 1080))
    };
    let displays = [(1, "MAIN".to_string()), (9, "AAAA-MSI".to_string()), (3, "BBBB-MSI".to_string())];

    let mut moved = screen(2, Some("aaaa-msi"));
    assert!(moved.sync_display(&displays));
    assert_eq!(moved.kind, screen(9, Some("aaaa-msi")).kind, "toma el id nuevo y conserva el UUID");
    assert!(!moved.sync_display(&displays), "ya al día");

    let mut gone = screen(5, Some("CCCC"));
    assert!(!gone.sync_display(&displays), "desconectada: se queda como estaba");

    let mut legacy = screen(3, None);
    assert!(legacy.sync_display(&displays));
    assert_eq!(legacy.kind, screen(3, Some("BBBB-MSI")).kind, "las antiguas toman el UUID de su pantalla");
    let mut legacy_gone = screen(2, None);
    assert!(!legacy_gone.sync_display(&displays), "sin su pantalla no se adivina cuál era");

    // El nombre de GDI que se guardaba antes en Windows pasa a la ruta del monitor.
    let mut gdi = screen(3, Some(r"\\.\DISPLAY3"));
    assert!(gdi.sync_display(&displays));
    assert_eq!(gdi.kind, screen(3, Some("BBBB-MSI")).kind);
    let mut gdi_gone = screen(4, Some(r"\\.\DISPLAY4"));
    assert!(gdi_gone.sync_display(&displays), "el nombre de GDI se olvida aunque no esté");
    assert_eq!(gdi_gone.kind, screen(4, None).kind);

    // Las configuraciones de antes no tienen `uuid`.
    let mut json = serde_json::to_value(screen(2, None)).unwrap();
    assert!(json["kind"].to_string().contains("display_id") && !json["kind"].to_string().contains("uuid"));
    json["kind"].as_object_mut().unwrap().values_mut().for_each(|v| {
        v.as_object_mut().map(|o| o.remove("uuid"));
    });
    let loaded: Source = serde_json::from_value(json).unwrap();
    assert_eq!(loaded.kind, screen(2, None).kind);
}

#[test]
fn old_configs_load_without_crop() {
    let mut source = Source::new("Pantalla", SourceKind::Display { display_id: 1, show_cursor: true, uuid: None }, (1920, 1080));
    source.crop = Crop { left: 4.0, ..Crop::default() };
    let mut json = serde_json::to_value(&source).unwrap();
    json.as_object_mut().unwrap().remove("crop");
    let loaded: Source = serde_json::from_value(json).unwrap();
    assert!(loaded.crop.is_empty());
}

#[test]
fn replay_length_is_free_within_its_range() {
    use super::{REPLAY_SECONDS, duration_label, parse_replay_seconds};
    let parsed = ["30", " 95 ", "1:30", "15:00", "4", "901", "1:75", "", "abc", "-30"].map(parse_replay_seconds);
    assert_eq!(parsed, [Some(30), Some(95), Some(90), Some(900), None, None, None, None, None, None]);
    assert!(REPLAY_SECONDS.iter().all(|s| parse_replay_seconds(&s.to_string()) == Some(*s)));
    assert_eq!([45, 120, 90].map(duration_label), ["45 s", "2 min", "1 min 30 s"]);

    let mut config = Config::default();
    assert_eq!(config.replay.seconds, 30);
    config.output.video_bitrate_kbps = 7_840;
    config.output.audio_bitrate_kbps = 160;
    assert_eq!(config.replay_bytes(30), 30_000_000);
}
