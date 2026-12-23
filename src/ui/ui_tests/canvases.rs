//! Lienzo vertical, transiciones, efectos, fuente de navegador y comprobaciones previas.

use super::{frame, open, open_shell, test_config};
use crate::config::{BrowserSource, Canvas, Mask, Platform, SourceKind, TransitionKind};
use crate::engine::FrameHealth;
use crate::ui::main_view::{format_count, preflight_problems};
use crate::ui::dialogs;
use gpui_kit::{AppContext as _, TestAppContext};
use gpui_kit::component::WindowExt as _;

#[gpui_kit::test]
fn vertical_canvas_has_its_own_positions(cx: &mut TestAppContext) {
    let (handle, main) = open(cx);
    cx.update_window(handle, |_, _, cx| {
        main.update(cx, |m, cx| {
            let id = m.add_source("Color".into(), SourceKind::Color { rgb: 0x112233 }, cx);
            let main_rect = m.source(id).unwrap().rect();
            // Al activar el vertical, la fuente recibe una posición encajada en él.
            m.config.vertical.enabled = true;
            m.vertical_changed(cx);
            m.set_editing(Canvas::Vertical, cx);
            assert_eq!(m.canvas(), (1080, 1920));
            let vertical = m.source(id).unwrap();
            assert_eq!(vertical.rect(), (0., 656., 1080., 608.), "1920×1080 encajado en 1080×1920");

            // Mover y ocultar en el vertical no toca el principal.
            m.test_drag((500., 900.), (500., 1000.), true, cx);
            m.edit_source(id, |s| s.visible = false);
            m.scene_changed(cx);
            assert_eq!(m.source(id).unwrap().rect(), (0., 756., 1080., 608.));
            assert!(!m.source(id).unwrap().visible);
            m.set_editing(Canvas::Main, cx);
            assert_eq!(m.source(id).unwrap().rect(), main_rect);
            assert!(m.source(id).unwrap().visible);

            // Deshacer: primero la visibilidad y luego el arrastre en el vertical.
            m.set_editing(Canvas::Vertical, cx);
            m.undo(cx);
            assert!(m.source(id).unwrap().visible);
            assert_eq!(m.source(id).unwrap().rect(), (0., 756., 1080., 608.));
            m.undo(cx);
            assert_eq!(m.source(id).unwrap().rect(), (0., 656., 1080., 608.));
            assert_eq!(m.selected, Some(id));

            // Desactivado el vertical, se vuelve a editar el principal.
            m.config.vertical.enabled = false;
            m.vertical_changed(cx);
            assert_eq!(m.editing_canvas(), Canvas::Main);
            assert_eq!(m.canvas(), (1920, 1080));
        });
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn media_source_editors_render(cx: &mut TestAppContext) {
    let mut config = test_config();
    let sources = [
        SourceKind::Browser(BrowserSource { url: "about:blank".into(), ..BrowserSource::default() }),
        SourceKind::Camera { device_id: "no-existe".into() },
        SourceKind::Video { path: "/no/existe.mp4".into(), looping: true, muted: false },
    ].map(|kind| {
        let name = kind.type_label();
        let mut source = config.new_source(name, kind);
        source.visible = false; // El editor funciona sin arrancar la captura ni el reproductor.
        source.effects.mask = Mask::Rounded;
        source.effects.remove_background = true;
        source.effects.shadow = true;
        let id = source.id;
        config.scenes[0].sources.push(source);
        (id, name)
    });
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    for (id, name) in sources {
        cx.update_window(handle, |_, window, cx| {
            main.update(cx, |m, cx| dialogs::edit_source(m, id, window, cx));
            frame(window, cx);
            assert!(window.has_active_dialog(cx), "editor de {name}");
            window.close_dialog(cx);
        })
        .unwrap();
    }
    main.update(cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "usa el selector del dispositivo")]
fn camera_properties_can_replace_a_disconnected_capture_device(cx: &mut TestAppContext) {
    let mut config = test_config();
    let mut source = config.new_source("Video Capture Device", SourceKind::Camera { device_id: "anterior".into() });
    source.visible = false;
    let id = source.id;
    let mut expected = source.clone();
    config.scenes[0].sources.push(source);
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |s, _| s.main().clone());
    cx.update_window(handle, |_, window, cx| {
        main.update(cx, |m, cx| dialogs::edit_source(m, id, window, cx));
    }).unwrap();
    cx.run_until_parked();
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    cx.update(|window, cx| frame(window, cx));
    let picker = cx.debug_bounds("camera-picker").expect("selector en propiedades");
    cx.simulate_click(gpui_kit::point(picker.left() + gpui_kit::px(15.), picker.center().y), gpui_kit::Modifiers::none());
    cx.simulate_keystrokes("down enter");
    expected.kind = SourceKind::Camera { device_id: String::new() };
    main.read_with(&cx, |m, _| assert_eq!(m.source(id).unwrap(), expected));
    let cameras = crate::engine::devices::list_cameras();
    if !cameras.is_empty() {
        cx.update(|window, cx| frame(window, cx));
        let picker = cx.debug_bounds("camera-picker").unwrap();
        cx.simulate_click(gpui_kit::point(picker.left() + gpui_kit::px(15.), picker.center().y), gpui_kit::Modifiers::none());
        cx.simulate_keystrokes("down down enter");
        let kind = main.read_with(&cx, |m, _| m.source(id).unwrap().kind);
        assert!(matches!(&kind, SourceKind::Camera { device_id } if cameras.iter().any(|d| d.id == *device_id)));
        expected.kind = kind;
    }
    main.update(&mut cx, |m, _| {
        assert_eq!(m.source(id).unwrap(), expected);
        assert!(m.can_undo());
        m.save_now();
        assert_eq!(crate::config::Config::load().active_scene().sources.iter().find(|s| s.id == id), Some(&expected));
        m.engine.shutdown();
    });
}

/// Pulsa el botón de archivo de las propiedades y responde al selector con `path`.
#[cfg(debug_assertions)]
fn choose_file(cx: &mut gpui_kit::VisualTestContext, path: &std::path::Path) {
    cx.update(|window, cx| frame(window, cx));
    let button = cx.debug_bounds("source-file").expect("botón de archivo en propiedades");
    cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
    assert!(cx.did_prompt_for_paths());
    let path = path.to_path_buf();
    cx.simulate_path_prompt_response(move |_| Some(vec![path]));
    cx.run_until_parked();
    cx.update(|window, cx| frame(window, cx));
}

/// Otra imagen en la misma fuente: conserva lo demás, y su nombre sólo sigue
/// al archivo si era el del anterior. Un archivo que no es una imagen no entra.
#[gpui_kit::test]
#[cfg(debug_assertions)]
fn the_image_of_a_source_can_be_replaced(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let image = |name: &str| {
        let path = dir.path().join(name);
        std::fs::copy("docs/icon.png", &path).unwrap();
        path
    };
    let (first, second, third) = (image("uno.png"), image("dos.png"), image("tres.png"));
    let broken = dir.path().join("nota.png");
    std::fs::write(&broken, "no es una imagen").unwrap();

    let mut config = test_config();
    let mut source = config.new_source("uno", SourceKind::Image { path: first.to_string_lossy().into() });
    (source.x, source.y, source.w, source.h, source.opacity) = (10., 20., 300., 200., 0.5);
    source.effects.shadow = true;
    let mut expected = source.clone();
    let id = source.id;
    config.scenes[0].sources.push(source);
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |s, _| s.main().clone());
    cx.update_window(handle, |_, window, cx| main.update(cx, |m, cx| dialogs::edit_source(m, id, window, cx))).unwrap();
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);

    choose_file(&mut cx, &second);
    expected.kind = SourceKind::Image { path: second.to_string_lossy().into() };
    expected.name = "dos".into();
    main.read_with(&cx, |m, _| assert_eq!(m.source(id).unwrap(), expected));

    choose_file(&mut cx, &broken);
    main.read_with(&cx, |m, _| assert_eq!(m.source(id).unwrap(), expected, "un archivo ilegible no cambia nada"));

    // Con un nombre propio, el archivo ya no lo cambia.
    main.update(&mut cx, |m, cx| {
        m.edit_source(id, |s| s.name = "Logo".into());
        m.scene_changed(cx);
    });
    cx.update(|window, cx| {
        window.close_dialog(cx);
        main.update(cx, |m, cx| dialogs::edit_source(m, id, window, cx));
    });
    choose_file(&mut cx, &third);
    expected.kind = SourceKind::Image { path: third.to_string_lossy().into() };
    expected.name = "Logo".into();
    main.update(&mut cx, |m, _| {
        assert_eq!(m.source(id).unwrap(), expected);
        assert!(m.can_undo());
        m.engine.shutdown();
    });
}

/// Una ventana cerrada se puede cambiar por otra sin volver a crear la fuente.
#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "usa el selector de ventana")]
fn window_properties_offer_another_window(cx: &mut TestAppContext) {
    let mut config = test_config();
    let mut source = config.new_source("App — Cerrada", SourceKind::Window { window_id: 0, title: "Cerrada".into() });
    source.visible = false;
    let id = source.id;
    config.scenes[0].sources.push(source);
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |s, _| s.main().clone());
    cx.update_window(handle, |_, window, cx| main.update(cx, |m, cx| dialogs::edit_source(m, id, window, cx))).unwrap();
    cx.run_until_parked();
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    cx.update(|window, cx| frame(window, cx));
    let picker = cx.debug_bounds("window-picker").expect("selector en propiedades");
    if !crate::engine::devices::list_shareable().windows.is_empty() {
        cx.simulate_click(gpui_kit::point(picker.left() + gpui_kit::px(15.), picker.center().y), gpui_kit::Modifiers::none());
        cx.simulate_keystrokes("down down enter");
        main.read_with(&cx, |m, _| {
            let source = m.source(id).unwrap();
            assert!(matches!(source.kind, SourceKind::Window { window_id, .. } if window_id != 0));
            assert_ne!(source.name, "App — Cerrada", "el nombre automático sigue a la ventana");
        });
    }
    main.update(&mut cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn transitions_follow_the_settings(cx: &mut TestAppContext) {
    let (handle, main) = open(cx);
    cx.update_window(handle, |_, _, cx| {
        main.update(cx, |m, cx| {
            m.add_scene(cx);
            assert!(m.engine.in_transition(), "por defecto, fundido al cambiar de escena");
            m.set_transition(Some(TransitionKind::Cut), None, cx);
            let first = m.config.scenes[0].id;
            m.config.active_scene = first;
            m.scene_changed(cx);
            assert!(!m.engine.in_transition(), "el corte es instantáneo");
            assert_eq!(m.config.transition.kind, TransitionKind::Cut);
        });
    })
    .unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

#[test]
fn preflight_lists_what_to_fix() {
    let mut config = test_config();
    assert!(preflight_problems(&config, false, &[]).is_empty(), "sin micro ni fuentes, nada que avisar");

    config.audio.mic_enabled = true;
    let problems = preflight_problems(&config, false, &[]);
    assert!(problems[0].contains("no recibe señal"), "{problems:?}");
    config.audio.mic_muted = true;
    assert!(preflight_problems(&config, true, &[])[0].contains("silenciado"));
    config.audio.mic_enabled = false;

    let source = config.new_source("Cámara", SourceKind::Camera { device_id: String::new() });
    let id = source.id;
    config.scenes[0].sources.push(source);
    let problems = preflight_problems(&config, true, &[(id, FrameHealth::Black)]);
    assert_eq!(problems, ["«Cámara» se ve en negro."]);
    assert!(preflight_problems(&config, true, &[(id, FrameHealth::Missing)])[0].contains("no muestra imagen"));
    assert!(preflight_problems(&config, true, &[(id, FrameHealth::Ok)]).is_empty());

    let kick = config.destinations.iter_mut().find(|d| d.platform == Platform::Kick).unwrap();
    kick.enabled = true;
    let problems = preflight_problems(&config, true, &[]);
    assert_eq!(problems, ["Kick: falta la clave de emisión."]);

    config.destinations.iter_mut().for_each(|d| d.enabled = false);
    let linkedin = config.destinations.iter_mut().find(|d| d.platform == Platform::LinkedIn).unwrap();
    (linkedin.enabled, linkedin.key) = (true, "clave".into());
    (config.video.width, config.video.height, config.video.fps) = (1920, 1080, 30);
    assert_eq!(preflight_problems(&config, true, &[]), ["LinkedIn: falta la URL del servidor."], "cambia con cada evento");
    let linkedin = config.destinations.iter_mut().find(|d| d.platform == Platform::LinkedIn).unwrap();
    linkedin.server = "rtmps://servidor:2935/live/1".into();
    assert!(preflight_problems(&config, true, &[]).is_empty());
    config.video.fps = 60;
    assert!(preflight_problems(&config, true, &[])[0].contains("30 fps"), "LinkedIn no admite 60 fps");
}

#[test]
fn counts_use_spanish_thousands() {
    assert_eq!(format_count(0), "0");
    assert_eq!(format_count(999), "999");
    assert_eq!(format_count(1234), "1.234");
    assert_eq!(format_count(1234567), "1.234.567");
}

#[gpui_kit::test]
fn youtube_vertical_signal_toggles_with_one_switch(cx: &mut TestAppContext) {
    let (handle, main) = open(cx);
    let id = cx
        .update_window(handle, |_, window, cx| {
            main.update(cx, |m, cx| {
                assert!(!m.config.vertical.enabled);
                let id = m.config.add_vertical_destination(Platform::YouTube).id;
                let enabled = |m: &crate::ui::main_view::MainView| m.config.destinations.iter().find(|d| d.id == id).unwrap().enabled;
                // Sin clave no se activa: se abren los ajustes.
                m.set_destination_enabled(id, true, window, cx);
                assert!(!enabled(m) && window.has_active_dialog(cx));
                window.close_dialog(cx);

                m.config.destinations.iter_mut().find(|d| d.id == id).unwrap().key = "clave-vertical".into();
                m.set_destination_enabled(id, true, window, cx);
                assert!(enabled(m) && m.config.vertical.enabled, "encender la señal enciende el lienzo vertical");
                let dest = m.config.destinations.iter().find(|d| d.id == id).unwrap().clone();
                assert_eq!(m.config.dest_canvas(&dest), Canvas::Vertical);

                // Sin emitir, apagarla no pide confirmación y el lienzo se queda.
                m.set_destination_enabled(id, false, window, cx);
                assert!(!enabled(m) && !window.has_active_dialog(cx) && m.config.vertical.enabled);

                // Apagar el lienzo vertical apaga la señal; el YouTube principal no se toca.
                m.set_destination_enabled(id, true, window, cx);
                let primary = m.config.primary_destination(Platform::YouTube).unwrap().id;
                m.config.destinations.iter_mut().find(|d| d.id == primary).unwrap().enabled = false;
                m.set_vertical_enabled(false, cx);
                assert!(!enabled(m));
                assert_eq!(m.config.primary_destination(Platform::YouTube).unwrap().canvas, Canvas::Main);
                id
            })
        })
        .unwrap();
    assert!(main.read_with(cx, |m, _| m.config.destinations.iter().any(|d| d.id == id && d.name == "YouTube vertical")));
    main.update(cx, |m, _| m.engine.shutdown());
}

/// El vertical se puede ver y colocar sin activarlo: ni destinos ni ajustes cambian.
#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
fn the_vertical_canvas_can_be_previewed_without_enabling_it(cx: &mut TestAppContext) {
    let (handle, main) = open(cx);
    let destinations = main.update(cx, |m, cx| {
        m.add_source("Color".into(), SourceKind::Color { rgb: 0x112233 }, cx);
        m.config.destinations.clone()
    });
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    cx.update(|window, cx| frame(window, cx));
    let button = cx.debug_bounds("vertical-preview").expect("botón de ver en vertical");
    cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
    main.update(&mut cx, |m, cx| {
        assert_eq!(m.shown_canvases(), Canvas::ALL);
        assert_eq!(m.canvas(), (1080, 1920), "se edita el vertical");
        assert!(!m.config.vertical.enabled);
        assert_eq!(m.config.destinations, destinations);
        assert!(m.config.destinations.iter().all(|d| m.config.dest_canvas(d) == Canvas::Main));
        // Lo que se añade mientras se ve también tiene su sitio en el vertical.
        let id = m.add_source("Otro".into(), SourceKind::Color { rgb: 0 }, cx);
        assert!(m.config.active_scene().sources.iter().find(|s| s.id == id).unwrap().vertical.is_some());
        m.toggle_vertical_preview(cx);
        assert_eq!((m.shown_canvases(), m.canvas()), (&[Canvas::Main][..], (1920, 1080)));
        // Activarlo de verdad deja sin sentido el modo de sólo ver.
        m.toggle_vertical_preview(cx);
        m.set_vertical_enabled(true, cx);
        assert!(!m.vertical_preview);
        m.toggle_vertical_preview(cx);
        assert!(!m.vertical_preview && m.shown_canvases() == Canvas::ALL);
        m.engine.shutdown();
    });
}

/// Con el vertical activado se ven los dos lienzos; se puede ocultar
/// cualquiera, pero nunca los dos, y el que se vuelve a mostrar pasa a editarse.
#[gpui_kit::test]
fn preview_shows_one_or_both_canvases(cx: &mut TestAppContext) {
    let (handle, main) = open(cx);
    cx.update_window(handle, |_, _, cx| {
        main.update(cx, |m, cx| {
            assert_eq!(m.shown_canvases(), [Canvas::Main]);
            m.toggle_canvas_shown(Canvas::Main, cx);
            assert_eq!(m.shown_canvases(), [Canvas::Main], "sin vertical no hay nada que alternar");

            m.set_vertical_enabled(true, cx);
            assert_eq!(m.shown_canvases(), Canvas::ALL);
            assert_eq!(m.editing_canvas(), Canvas::Main);

            m.toggle_canvas_shown(Canvas::Main, cx);
            assert_eq!(m.shown_canvases(), [Canvas::Vertical]);
            assert_eq!(m.editing_canvas(), Canvas::Vertical, "se edita el único que se ve");
            assert_eq!(m.config.ui.hidden_canvases, [Canvas::Main], "se recuerda entre sesiones");
            m.set_editing(Canvas::Main, cx);
            assert_eq!(m.editing_canvas(), Canvas::Vertical, "no se edita un lienzo oculto");

            m.toggle_canvas_shown(Canvas::Vertical, cx);
            assert_eq!(m.shown_canvases(), [Canvas::Vertical], "siempre queda uno a la vista");

            m.toggle_canvas_shown(Canvas::Main, cx);
            assert_eq!(m.shown_canvases(), Canvas::ALL);
            assert_eq!(m.editing_canvas(), Canvas::Main, "el que se muestra pasa a editarse");

            m.set_vertical_enabled(false, cx);
            assert_eq!(m.shown_canvases(), [Canvas::Main]);
            assert_eq!(m.editing_canvas(), Canvas::Main);
        })
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
}
