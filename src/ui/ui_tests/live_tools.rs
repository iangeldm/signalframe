//! Herramientas del directo: atajos y mezclador.

use super::{frame, open_shell, test_config};
use gpui_kit::{AppContext as _, TestAppContext};
use gpui_kit::component::WindowExt as _;
use crate::config::{AudioFilter, AudioInputId, ExtraAudioKind, FilterPreset, MouseAction};
use ::platform::hotkeys::{HotkeyEvent, Keys};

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
        m.set_hotkey_action(keys, MouseAction::ToggleSystemAudio, cx);
        m.on_hotkey(HotkeyEvent::Pressed(0), cx);
        assert!(m.config.audio.system_muted);
        // Un aviso tardío de un atajo ya borrado no hace nada.
        m.remove_hotkey(keys, cx);
        m.on_hotkey(HotkeyEvent::Pressed(0), cx);
        m.on_hotkey(HotkeyEvent::Released(0), cx);
        assert!(m.config.audio.system_muted);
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
