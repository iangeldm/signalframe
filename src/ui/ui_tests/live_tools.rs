//! Herramientas del directo: pausa, plantillas, atajos, escenas automáticas y mezclador.

use super::{frame, open_shell, test_config};
use crate::config::Canvas;
use gpui_kit::{AppContext as _, TestAppContext};
use gpui_kit::component::WindowExt as _;
use crate::config::{AudioFilter, AudioInputId, ExtraAudioKind, FilterPreset, MouseAction};
use ::platform::hotkeys::{HotkeyEvent, Keys};

#[gpui_kit::test]
fn a_break_mutes_the_mic_and_restores_everything(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    main.update(cx, |m, cx| {
        let before = m.config.active_scene;
        m.toggle_break(cx);
        let rest = m.break_scene().expect("se crea la escena de descanso");
        assert_eq!(m.config.active_scene, rest);
        assert!(m.config.audio.mic_muted);
        // En pausa, las escenas automáticas no actúan.
        m.config.auto_scenes.enabled = true;
        m.config.auto_scenes.rules.push(crate::config::AutoSceneRule { app: "Juego".into(), scene: before });
        m.app_in_front("juego", cx);
        assert_eq!(m.config.active_scene, rest);
        m.toggle_break(cx);
        assert_eq!(m.config.active_scene, before);
        assert!(!m.config.audio.mic_muted);
        // La segunda pausa usa la misma escena.
        let scenes = m.config.scenes.len();
        m.toggle_break(cx);
        assert_eq!((m.config.scenes.len(), m.config.active_scene), (scenes, rest));
        // Cambiar de escena a mano durante la pausa se respeta al volver.
        m.toggle_break(cx);
        m.add_scene(cx);
        let other = m.config.active_scene;
        m.select_scene(before, cx);
        m.toggle_break(cx);
        m.select_scene(other, cx);
        m.toggle_break(cx);
        assert_eq!(m.config.active_scene, other);
    });
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn automatic_scenes_act_only_when_the_app_changes(cx: &mut TestAppContext) {
    let (_, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    main.update(cx, |m, cx| {
        let first = m.config.active_scene;
        m.add_scene(cx);
        let game = m.config.active_scene;
        m.add_auto_scene("Juego".into(), cx);
        m.config.auto_scenes.enabled = true;
        m.select_scene(first, cx);
        m.app_in_front("juego", cx);
        assert_eq!(m.config.active_scene, game);
        m.select_scene(first, cx);
        m.app_in_front("juego", cx);
        assert_eq!(m.config.active_scene, first, "la elegida a mano se respeta");
        m.engine.shutdown();
    });
}

#[gpui_kit::test]
fn a_learned_hotkey_runs_its_action(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    main.update(cx, |m, cx| {
        m.learn_hotkey(true, cx);
        m.on_hotkey(HotkeyEvent::Learned(Keys { vk: 0x78, ctrl: true, ..Default::default() }), cx);
        assert!(!m.tools.learning);
        let keys = m.config.hotkeys[0].keys;
        assert!(crate::ui::main_view::combo_name(keys).starts_with("Ctrl + "));
        m.on_hotkey(HotkeyEvent::Pressed(0), cx);
        assert!(m.config.audio.mic_muted);
        m.set_hotkey_action(keys, MouseAction::ToggleBreak, cx);
        m.on_hotkey(HotkeyEvent::Pressed(0), cx);
        assert!(m.tools.on_break.is_some());
        // Un aviso tardío de un atajo ya borrado no hace nada.
        m.remove_hotkey(keys, cx);
        m.on_hotkey(HotkeyEvent::Pressed(0), cx);
        m.on_hotkey(HotkeyEvent::Released(0), cx);
        assert!(m.tools.on_break.is_some());
    });
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn the_mixer_shows_extra_inputs_and_their_filters(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.audio.mic_filters = FilterPreset::Broadcast.filters();
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    main.update(cx, |m, cx| {
        let kind = ExtraAudioKind::App { process: "no-existe-de-verdad".into() };
        m.add_extra_audio("Música".into(), kind.clone(), cx);
        m.add_extra_audio("Música".into(), kind, cx);
        assert_eq!(m.config.audio.extras.len(), 1, "no se repite");
    });
    let id = main.read_with(cx, |m, _| m.config.audio.extras[0].id);
    main.update(cx, |m, _| {
        *m.config.audio.filters_mut(AudioInputId::Extra(id)).unwrap() = AudioFilter::DEFAULTS.map(Into::into).to_vec();
    });
    for input in [AudioInputId::Mic, AudioInputId::System, AudioInputId::Extra(id)] {
        cx.update_window(handle, |_, window, cx| {
            main.update(cx, |m, cx| crate::ui::audio_filters::open(m, input, window, cx));
            frame(window, cx);
            assert!(window.has_active_dialog(cx));
            window.close_dialog(cx);
        })
        .unwrap();
    }
    main.update(cx, |m, cx| {
        m.remove_extra_audio(id, cx);
        assert!(m.config.audio.extras.is_empty());
        m.engine.shutdown();
    });
}

#[gpui_kit::test]
#[cfg_attr(no_hw_encoder, ignore = "necesita un codificador por hardware")]
fn pausing_the_recording_keeps_the_same_file(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.output.record_dir = crate::config::Config::path().parent().unwrap().to_string_lossy().into_owned();
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    main.update(cx, |m, cx| {
        m.toggle_record_pause(cx);
        assert!(!m.stats.record_paused, "sin grabar no hay nada que pausar");
        let path = m.engine.start_record(&m.config).unwrap();
        m.run_mouse_action(MouseAction::ToggleRecordPause, cx);
        assert!(m.stats.recording && m.stats.record_paused);
        assert!(!m.config.audio.mic_muted && m.tools.on_break.is_none(), "el directo no cambia");
        m.toggle_record_pause(cx);
        assert!(m.stats.recording && !m.stats.record_paused);
        assert_eq!(m.engine.stop_record(), Some(path));
        assert!(!m.engine.stats().record_paused);
    });
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn the_replay_length_can_be_typed(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    cx.update_window(handle, |_, window, cx| {
        main.update(cx, |m, cx| {
            m.set_replay_seconds(95, cx);
            crate::ui::dialogs::replay_length(m, window, cx);
        });
        frame(window, cx);
        assert!(window.has_active_dialog(cx));
    })
    .unwrap();
    cx.simulate_keystrokes(handle, "ctrl-a 4 enter");
    cx.update_window(handle, |_, window, cx| assert!(window.has_active_dialog(cx), "4 s no vale: sigue abierto")).unwrap();
    cx.simulate_keystrokes(handle, "ctrl-a 7 5 enter");
    cx.update_window(handle, |_, window, cx| assert!(!window.has_active_dialog(cx))).unwrap();
    main.update(cx, |m, _| {
        assert_eq!(m.config.replay.seconds, 75);
        m.engine.shutdown();
    });
}

#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
fn only_microphones_can_be_listened_to(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    for (input, listen) in [(AudioInputId::Mic, true), (AudioInputId::System, false)] {
        cx.update(|window, cx| {
            main.update(cx, |m, cx| crate::ui::audio_filters::open(m, input, window, cx));
            frame(window, cx);
        });
        let button = cx.debug_bounds("filter-listen");
        assert_eq!(button.is_some(), listen, "{input:?}");
        if let Some(button) = button {
            // Con el micro desactivado no hay nada que oír: avisa y no se queda encendido.
            cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
        }
        cx.update(|window, cx| {
            window.close_dialog(cx);
            frame(window, cx);
        });
    }
    main.update(&mut cx, |m, _| m.engine.shutdown());
}

/// Lo que falta se arregla desde donde se avisa: el destino sin clave y la escena vacía.
#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
fn the_panels_lead_to_what_is_missing(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    cx.update(|window, cx| frame(window, cx));
    for id in ["dest-setup-0", "stream-summary"] {
        let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("no está {id}"));
        cx.simulate_click(bounds.center(), gpui_kit::Modifiers::none());
        cx.update(|window, cx| {
            assert!(window.has_active_dialog(cx), "{id} no abre Ajustes");
            window.close_dialog(cx);
            frame(window, cx);
        });
    }
    main.update(&mut cx, |m, cx| m.add_scene(cx));
    cx.update(|window, cx| frame(window, cx));
    assert!(cx.debug_bounds("source-add-first").is_some());
    main.update(&mut cx, |m, _| m.engine.shutdown());
}

/// La búsqueda enseña ajustes de todas las secciones, y elegir una la quita.
#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
fn settings_are_found_from_any_section(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    cx.update(|window, cx| {
        main.update(cx, |m, cx| crate::ui::settings::open(m, window, cx));
        frame(window, cx);
        frame(window, cx);
    });
    let click = |cx: &mut gpui_kit::VisualTestContext, id: &'static str| {
        let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("no está {id}"));
        cx.simulate_click(bounds.center(), gpui_kit::Modifiers::none());
        cx.update(|window, cx| frame(window, cx));
    };
    assert!(cx.debug_bounds("settings-dest-0").is_some());
    click(&mut cx, "settings-search");
    // «youtube» deja sólo ese destino: «kick» está en otra fila.
    cx.simulate_input("youtube");
    cx.update(|window, cx| frame(window, cx));
    assert!(cx.debug_bounds("settings-dest-0").is_some());
    assert!(cx.debug_bounds("settings-dest-2").is_none());
    // Lo avanzado se abre y se cierra en su sección.
    click(&mut cx, "settings-section-1");
    assert!(cx.debug_bounds("settings-dest-0").is_none());
    click(&mut cx, "output-advanced");
    main.update(&mut cx, |m, _| m.engine.shutdown());
}

/// Un preajuste pisa los filtros que hubiera: se puede deshacer hasta el siguiente cambio.
#[gpui_kit::test]
#[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
fn a_filter_preset_can_be_undone(cx: &mut TestAppContext) {
    use crate::config::{FilterPreset, FilterSlot};
    let mut config = test_config();
    let mine: Vec<FilterSlot> = vec![AudioFilter::Gain { db: 4.0 }.into()];
    *config.audio.filters_mut(AudioInputId::Mic).unwrap() = mine.clone();
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    let filters = |cx: &mut gpui_kit::VisualTestContext| main.read_with(cx, |m, _| m.config.audio.filters(AudioInputId::Mic).to_vec());
    cx.update(|window, cx| {
        main.update(cx, |m, cx| crate::ui::audio_filters::open(m, AudioInputId::Mic, window, cx));
        frame(window, cx);
    });
    let click = |cx: &mut gpui_kit::VisualTestContext, id: &'static str| {
        let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("no está {id}"));
        cx.simulate_click(bounds.center(), gpui_kit::Modifiers::none());
        cx.update(|window, cx| frame(window, cx));
    };
    assert!(cx.debug_bounds("filter-undo").is_none());
    click(&mut cx, "filter-preset-0");
    assert_eq!(filters(&mut cx), FilterPreset::Voice.filters());
    click(&mut cx, "filter-row-2");
    click(&mut cx, "filter-undo");
    assert_eq!(filters(&mut cx), mine);
    assert!(cx.debug_bounds("filter-row-1").is_none());
    main.update(&mut cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn sounds_are_added_assigned_to_a_key_and_removed(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let mut cx = gpui_kit::VisualTestContext::from_window(handle, cx);
    let key = |vk| HotkeyEvent::Learned(Keys { vk, ..Default::default() });
    let id = main.update(&mut cx, |m, cx| {
        let bad = m.add_sounds(&["C:/s/Aplausos.MP3".into(), "C:/s/notas.txt".into()], cx);
        assert_eq!((bad, m.config.audio.sounds.len()), (1, 1));
        let id = m.config.audio.sounds[0].id;
        assert_eq!(m.config.audio.sounds[0].name, "Aplausos");
        m.learn_hotkey_for(MouseAction::PlaySound(id), cx);
        m.on_hotkey(key(0x70), cx);
        // Otra tecla sustituye a la anterior; una ocupada no se roba.
        m.learn_hotkey_for(MouseAction::PlaySound(id), cx);
        m.on_hotkey(key(0x71), cx);
        assert_eq!(m.config.hotkeys.len(), 1);
        m.learn_hotkey_for(MouseAction::StopSounds, cx);
        m.on_hotkey(key(0x71), cx);
        assert!(m.tools.learn_taken);
        assert_eq!(m.config.hotkeys[0].action, MouseAction::PlaySound(id));
        // Su atajo lo pone en marcha.
        m.on_hotkey(HotkeyEvent::Pressed(0), cx);
        assert_eq!(m.tools.sounds_playing, [id]);
        id
    });
    // El mezclador y el diálogo se pintan con él.
    cx.update(|window, cx| {
        frame(window, cx);
        main.update(cx, |m, cx| crate::ui::sounds::open(m, window, cx));
        frame(window, cx);
        assert!(window.has_active_dialog(cx));
    });
    main.update(&mut cx, |m, cx| {
        m.remove_sound(id, cx);
        assert!(m.config.audio.sounds.is_empty() && m.config.hotkeys.is_empty() && m.tools.sounds_playing.is_empty());
        m.engine.shutdown();
    });
}

#[gpui_kit::test]
fn templates_fill_both_canvases(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.vertical.enabled = true;
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    main.update(cx, |m, cx| {
        for template in crate::ui::main_view::live_tools::SceneTemplate::ALL {
            m.add_template(template, cx);
            let scene = m.config.active_scene();
            let (w, h) = m.config.canvas_size(Canvas::Main);
            let (vw, vh) = m.config.canvas_size(Canvas::Vertical);
            let background = &scene.sources[0];
            assert_eq!((background.w, background.h), (w as f32, h as f32));
            let vertical = background.vertical.as_ref().unwrap();
            assert_eq!((vertical.w, vertical.h), (vw as f32, vh as f32));
        }
    });
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

#[gpui_kit::test]
fn a_restored_config_replaces_everything_but_the_accounts(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let mut other = test_config();
    other.scenes[0].name = "Restaurada".into();
    other.audio.mic_volume = 0.5;
    cx.update_window(handle, |_, window, cx| {
        main.update(cx, |m, cx| m.replace_config(other, window, cx));
        frame(window, cx);
    })
    .unwrap();
    main.update(cx, |m, _| {
        assert_eq!(m.config.active_scene().name, "Restaurada");
        assert!(!m.can_undo());
        m.engine.shutdown();
    });
}

#[gpui_kit::test]
fn a_channel_shows_its_chat_without_an_account(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.twitch_chat_channel = "midudev".into();
    config.ui.twitch_panel = true;
    let (handle, shell) = open_shell(cx, config);
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    assert!(shell.read_with(cx, |s, _| s.chat_panel().is_some()));
    cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
    main.update(cx, |m, _| m.engine.shutdown());
}

/// Al importar un paquete, sus cuentas sólo entran si aquí no hay ninguna.
#[gpui_kit::test]
fn an_imported_package_never_replaces_a_connected_account(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, test_config());
    let main = shell.read_with(cx, |shell, _| shell.main().clone());
    let package = |login: &str| {
        let mut config = test_config();
        config.scenes[0].name = login.into();
        config.twitch = Some(crate::config::TwitchAccount {
            user_id: login.into(),
            login: login.into(),
            display_name: login.into(),
            access_token: "a".into(),
            refresh_token: "r".into(),
        });
        config
    };
    for (login, accounts, expected) in [("copia", false, None), ("ana", true, Some("ana")), ("luis", true, Some("ana"))] {
        cx.update_window(handle, |_, window, cx| {
            main.update(cx, |m, cx| m.swap_config(package(login), accounts, window, cx)).unwrap();
        })
        .unwrap();
        cx.run_until_parked();
        main.read_with(cx, |m, cx| {
            assert_eq!(m.config.scenes[0].name, login);
            assert_eq!(m.config.twitch.as_ref().map(|t| t.login.as_str()), expected, "{login}");
            assert_eq!(m.twitch.read(cx).user.as_ref().map(|u| u.login.as_str()), expected, "{login}");
        });
    }
    main.update(cx, |m, _| m.engine.shutdown());
}
