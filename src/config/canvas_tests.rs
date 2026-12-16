// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
use super::*;

#[test]
fn layouts_are_per_canvas() {
    let mut source = Source::new("Cámara", SourceKind::Camera { device_id: String::new() }, (1920, 1080));
    let main = source.layout(Canvas::Main);
    assert_eq!(source.layout(Canvas::Vertical), main, "sin posición vertical se usa la principal");

    let mut view = source.view(Canvas::Vertical);
    view.set_rect((10.0, 20.0, 300.0, 400.0));
    view.visible = false;
    view.name = "Cara".into();
    source.apply_view(Canvas::Vertical, view);
    assert_eq!(source.layout(Canvas::Main), main, "el principal no cambia");
    let vertical = source.layout(Canvas::Vertical);
    assert_eq!((vertical.x, vertical.y, vertical.w, vertical.h, vertical.visible), (10.0, 20.0, 300.0, 400.0, false));
    assert_eq!(source.name, "Cara", "el resto de cambios van a la fuente");
}

#[test]
fn normalize_repairs_both_layouts_and_ids() {
    let mut config = Config::default();
    let mut source = Source::new("Cámara", SourceKind::Camera { device_id: String::new() }, (1920, 1080));
    (source.x, source.w, source.crop.left) = (f32::NAN, 0.0, -5.0);
    let crop = Crop { top: f32::NAN, ..Crop::default() };
    source.vertical = Some(Layout { x: 1e9, h: f32::INFINITY, crop, ..source.layout(Canvas::Main) });
    source.id = config.scenes[0].id;
    config.scenes[0].sources.push(source);
    config.normalize();
    let source = &config.scenes[0].sources[0];
    assert_ne!(source.id, config.scenes[0].id, "id repetido");
    let main = source.layout(Canvas::Main);
    assert_eq!((main.x, main.w, main.crop.left), (0.0, 1.0, 0.0));
    let vertical = source.layout(Canvas::Vertical);
    assert_eq!((vertical.x, vertical.h, vertical.crop.top), (32768.0, 64.0, 0.0));
}

#[test]
fn vertical_layouts_fit_the_main_canvas() {
    let mut config = Config::default();
    let mut source = Source::new("Pantalla", SourceKind::Display { display_id: 1, show_cursor: true, uuid: None }, (1920, 1080));
    source.set_rect((960.0, 540.0, 960.0, 540.0));
    config.scenes[0].sources.push(source);
    config.ensure_vertical_layouts();
    assert!(config.scenes[0].sources[0].vertical.is_none(), "sólo con el vertical activado");
    config.vertical.enabled = true;
    config.ensure_vertical_layouts();
    let layout = config.scenes[0].sources[0].vertical.unwrap();
    assert_eq!((layout.x, layout.y, layout.w, layout.h), (540.0, 960.0, 540.0, 304.0));

    // Las fuentes nuevas llevan su posición por defecto en cada lienzo.
    let camera = config.new_source("Cámara", SourceKind::Camera { device_id: String::new() });
    assert_eq!(camera.rect(), Source::new("", camera.kind.clone(), (1920, 1080)).rect());
    let vertical = camera.layout(Canvas::Vertical);
    assert!(vertical.x + vertical.w <= 1080.0 && vertical.y + vertical.h <= 1920.0);
    let projected = config.scenes[0].for_canvas(Canvas::Vertical);
    assert_eq!(projected.sources[0].rect(), (540.0, 960.0, 540.0, 304.0));
}

#[test]
fn destinations_use_the_vertical_canvas_only_when_enabled() {
    let mut config = Config::default();
    let tiktok = config.destinations.iter().find(|d| d.platform == Platform::TikTok).unwrap().clone();
    assert_eq!(tiktok.canvas, Canvas::Vertical);
    assert_eq!(config.dest_canvas(&tiktok), Canvas::Main);
    config.vertical.enabled = true;
    assert_eq!(config.dest_canvas(&tiktok), Canvas::Vertical);
    assert_eq!(config.canvas_bitrate(Canvas::Vertical), config.vertical.bitrate_kbps);
}

#[test]
fn second_youtube_signal_goes_vertical() {
    let mut config = Config::default();
    let main_id = config.primary_destination(Platform::YouTube).unwrap().id;
    let vertical = config.add_vertical_destination(Platform::YouTube);
    assert_eq!((vertical.name.as_str(), vertical.canvas, vertical.enabled), ("YouTube vertical", Canvas::Vertical, false));
    assert!(vertical.needs_vertical());
    // Va justo detrás del YouTube principal, que sigue siendo el vinculado a la cuenta.
    let ix = config.destinations.iter().position(|d| d.id == vertical.id).unwrap();
    assert_eq!(config.destinations[ix - 1].id, main_id);
    assert_eq!(config.primary_destination(Platform::YouTube).unwrap().id, main_id);
    // Las plataformas verticales no dependen del interruptor.
    assert!(!Destination::new(Platform::TikTok).needs_vertical());
}

#[test]
fn saved_profiles_get_new_platforms_before_custom_destinations() {
    let mut config = Config::default();
    config.destinations.retain(|d| d.platform != Platform::Facebook);
    let custom = Destination::new(Platform::Custom);
    config.destinations.push(custom.clone());
    config.normalize();
    let facebook = config.destinations.iter().position(|d| d.platform == Platform::Facebook).unwrap();
    assert!(!config.destinations[facebook].enabled);
    assert_eq!(config.destinations[facebook].server, "rtmps://live-api-s.facebook.com:443/rtmp");
    assert_eq!(config.destinations[facebook + 1].id, custom.id, "antes de los personalizados");
    let before = config.destinations.len();
    config.normalize();
    assert_eq!(config.destinations.len(), before, "no se duplica");
    assert_eq!(Config::default().destinations.len(), Platform::ALL.len() - 1, "sin personalizado de serie");
}

#[test]
fn old_configs_load_without_new_fields() {
    let source = Source::new("Pantalla", SourceKind::Display { display_id: 1, show_cursor: true, uuid: None }, (1920, 1080));
    let json = serde_json::to_value(&source).unwrap();
    assert!(json.get("vertical").is_none() && json.get("effects").is_none(), "no se guardan si no se usan");
    let loaded: Source = serde_json::from_value(json).unwrap();
    assert_eq!(loaded.effects, Effects::default());
    let dest: Destination =
        serde_json::from_str(r#"{"id":1,"platform":"Twitch","name":"Twitch","enabled":true,"server":"s","key":"k"}"#).unwrap();
    assert_eq!(dest.canvas, Canvas::Main);
    let config: Config = serde_json::from_str("{}").unwrap();
    assert_eq!(config.transition, TransitionSettings::default());
    assert!(!config.vertical.enabled && config.output.dynamic_bitrate);
    assert!(config.hide_notifications, "los avisos se ocultan por defecto, también en configuraciones de antes");
    assert!(config.check_updates, "se buscan versiones nuevas por defecto");
    assert_eq!(config.last_version, "0.4.0", "un perfil de antes viene de la 0.4.0 o de una anterior");
    assert_eq!(Config::default().last_version, env!("CARGO_PKG_VERSION"), "uno nuevo, de esta");
}

#[test]
fn browser_urls_are_normalized() {
    let url = |u: &str| BrowserSource { url: u.into(), ..BrowserSource::default() }.resolved_url();
    assert_eq!(url(""), None);
    assert_eq!(url("streamlabs.com/alert"), Some("https://streamlabs.com/alert".into()));
    assert_eq!(url("http://localhost:3000"), Some("http://localhost:3000".into()));
    assert_eq!(url(r"C:\Users\yo\overlay.html"), Some("file:///C:/Users/yo/overlay.html".into()));
    assert_eq!(url("D:/overlays/alerta.html"), Some("file:///D:/overlays/alerta.html".into()));
    assert_eq!(url(r"\\nas\overlays\chat.html"), Some("file://nas/overlays/chat.html".into()));
    assert!(url(r"~\overlay.html").unwrap().starts_with("file:///"));
}

#[test]
fn transition_durations() {
    let mut t = TransitionSettings::default();
    assert_eq!(t.duration(), std::time::Duration::from_millis(300));
    t.kind = TransitionKind::Cut;
    assert!(t.duration().is_zero());
}
