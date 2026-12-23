//! Soundboard: los botones del mezclador y el diálogo para prepararlos.

use super::main_view::{MainView, combo_name};
use super::{lucide, palette};
use crate::config::{MouseAction, Sound};
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::path::PathBuf;

impl MainView {
    /// Desde un atajo: siempre empieza de nuevo.
    pub fn play_sound(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(sound) = self.config.audio.sounds.iter().find(|s| s.id == id) else { return };
        self.engine.play_sound(sound, self.config.audio.hear_sounds);
        self.refresh_sounds(cx);
    }

    /// Desde su botón: si está sonando, lo para.
    pub fn toggle_sound(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.tools.sounds_playing.contains(&id) {
            self.stop_sounds(Some(id), cx);
        } else {
            self.play_sound(id, cx);
        }
    }

    pub fn stop_sounds(&mut self, id: Option<u64>, cx: &mut Context<Self>) {
        self.engine.stop_sounds(id);
        self.refresh_sounds(cx);
    }

    /// Lo que suena ahora y lo que no se ha podido leer. Mientras suena algo se
    /// vuelve a mirar cada poco, para apagar su botón a tiempo.
    fn refresh_sounds(&mut self, cx: &mut Context<Self>) {
        for id in self.engine.take_failed_sounds() {
            if let Some(sound) = self.config.audio.sounds.iter().find(|s| s.id == id) {
                let text = trf!(
                    "No se puede reproducir «{}». Comprueba que el archivo sigue en {}",
                    "Can't play “{}”. Check that the file is still at {}",
                    sound.name,
                    sound.path
                );
                self.toast(Notification::warning(text), cx);
            }
        }
        let playing = self.engine.sounds_playing();
        if playing.is_empty() {
            self.tools.sounds_poll = None;
        } else if self.tools.sounds_poll.is_none() {
            self.tools.sounds_poll = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
                    let more = this.update(cx, |this, cx| {
                        this.refresh_sounds(cx);
                        this.tools.sounds_poll.is_some()
                    });
                    if !more.unwrap_or(false) {
                        break;
                    }
                }
            }));
        }
        if playing != self.tools.sounds_playing {
            self.tools.sounds_playing = playing;
            cx.notify();
        }
    }

    /// Añade archivos de sonido y devuelve cuántos no valen.
    pub fn add_sounds(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) -> usize {
        let (good, bad): (Vec<_>, Vec<_>) = paths.iter().partition(|p| Sound::supported(p));
        self.config.audio.sounds.extend(good.into_iter().map(|p| Sound::new(p)));
        self.audio_changed(cx);
        bad.len()
    }

    /// Quita un sonido y las teclas que lo disparaban.
    pub fn remove_sound(&mut self, id: u64, cx: &mut Context<Self>) {
        self.config.audio.sounds.retain(|s| s.id != id);
        self.config.hotkeys.retain(|h| h.action != MouseAction::PlaySound(id));
        self.config.mouse_buttons.retain(|b| b.action != MouseAction::PlaySound(id));
        self.apply_hotkeys(cx);
        self.apply_mouse_buttons(cx);
        self.audio_changed(cx);
        self.refresh_sounds(cx);
    }

    /// Botones del soundboard, al pie de los canales del mezclador.
    pub(super) fn sound_buttons(&self, main: &WeakEntity<Self>, cx: &App) -> Option<Div> {
        let sounds = &self.config.audio.sounds;
        if sounds.is_empty() {
            return None;
        }
        let playing = &self.tools.sounds_playing;
        let buttons = sounds.iter().map(|sound| {
            let id = sound.id;
            let on = playing.contains(&id);
            let main = main.clone();
            let keys = self.sound_keys(id);
            Button::new(("sound", id as usize))
                .small()
                .max_w(px(180.))
                .icon(lucide(if on { "square" } else { "play" }))
                .map(|b| if on { b.primary() } else { b.secondary() })
                .label(sound.name.clone())
                .when_some(keys, |b, keys| b.tooltip(keys))
                .on_click(move |_, _, cx| {
                    main.update(cx, |m, cx| m.toggle_sound(id, cx)).ok();
                })
        });
        let stop = main.clone();
        Some(
            v_flex()
                .gap_1p5()
                .px_3()
                .py_2()
                .child(
                    h_flex()
                        .h(px(20.))
                        .justify_between()
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child(tr("Sonidos", "Sounds")))
                        .when(!playing.is_empty(), |el| {
                            el.child(
                                Button::new("sounds-stop")
                                    .ghost()
                                    .xsmall()
                                    .icon(lucide("circle-stop"))
                                    .label(tr("Parar todo", "Stop all"))
                                    .on_click(move |_, _, cx| {
                                        stop.update(cx, |m, cx| m.stop_sounds(None, cx)).ok();
                                    }),
                            )
                        }),
                )
                .child(h_flex().flex_wrap().gap_1p5().children(buttons)),
        )
    }

    /// Primera combinación que dispara un sonido.
    fn sound_keys(&self, id: u64) -> Option<String> {
        self.config.hotkeys.iter().find(|h| h.action == MouseAction::PlaySound(id)).map(|h| combo_name(h.keys))
    }
}

pub fn open(_: &mut MainView, window: &mut Window, cx: &mut Context<MainView>) {
    let main = cx.entity();
    let editor = cx.new(|cx| {
        let observer = cx.observe(&main, |_, _, cx| cx.notify());
        // Al cerrar se deja de esperar una tecla.
        cx.on_release(|this: &mut SoundsEditor, cx| {
            this.main
                .update(cx, |m, cx| {
                    if m.tools.learning_for.is_some() {
                        m.learn_hotkey(false, cx);
                    }
                })
                .ok();
        })
        .detach();
        SoundsEditor { main: main.downgrade(), rows: Vec::new(), _observer: observer }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(tr("Sonidos", "Sounds")).w(px(640.)).child(editor.clone())
    });
}

struct Row {
    id: u64,
    name: Entity<InputState>,
    volume: Entity<SliderState>,
    _subs: [Subscription; 2],
}

struct SoundsEditor {
    main: WeakEntity<MainView>,
    rows: Vec<Row>,
    _observer: Subscription,
}

impl SoundsEditor {
    /// Crea los controles de los sonidos nuevos y suelta los de los quitados.
    fn sync(&mut self, sounds: &[Sound], window: &mut Window, cx: &mut Context<Self>) {
        self.rows.retain(|row| sounds.iter().any(|s| s.id == row.id));
        for sound in sounds {
            let id = sound.id;
            if self.rows.iter().any(|row| row.id == id) {
                continue;
            }
            let name = cx.new(|cx| InputState::new(window, cx).default_value(sound.name.clone()).placeholder(tr("Nombre", "Name")));
            let volume = cx.new(|_| SliderState::new().min(0.).max(1.5).step(0.01).default_value(sound.volume));
            let renamed = cx.subscribe(&name, move |this: &mut Self, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().trim().to_string();
                    this.edit(id, cx, |s| {
                        if !text.is_empty() {
                            s.name = text;
                        }
                    });
                }
            });
            let dragged = cx.subscribe(&volume, move |this: &mut Self, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = event;
                let value = v.start();
                this.edit(id, cx, |s| s.volume = value);
            });
            self.rows.push(Row { id, name, volume, _subs: [renamed, dragged] });
        }
    }

    fn edit(&self, id: u64, cx: &mut Context<Self>, change: impl FnOnce(&mut Sound)) {
        self.main
            .update(cx, |m, cx| {
                if let Some(sound) = m.config.audio.sounds.iter_mut().find(|s| s.id == id) {
                    change(sound);
                    m.audio_changed(cx);
                }
            })
            .ok();
    }

    fn pick(&self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("Añadir sonidos", "Add sounds").into()),
        });
        let main = self.main.clone();
        cx.spawn_in(window, async move |_, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            cx.update(|window, cx| {
                let bad = main.update(cx, |m, cx| m.add_sounds(&paths, cx)).unwrap_or(0);
                if bad > 0 {
                    window.push_notification(
                        Notification::warning(tr(
                            "Algún archivo no se ha añadido: usa MP3, WAV, M4A, AAC, FLAC o WMA.",
                            "Some files weren't added: use MP3, WAV, M4A, AAC, FLAC or WMA.",
                        )),
                        cx,
                    );
                }
            })
            .ok();
        })
        .detach();
    }

    fn row(&self, row: &Row, m: &MainView, cx: &App) -> Div {
        let theme = cx.theme();
        let id = row.id;
        let key = id as usize;
        let playing = m.tools.sounds_playing.contains(&id);
        let learning = m.tools.learning_for == Some(MouseAction::PlaySound(id));
        let keys = m.sound_keys(id);
        let on = |f: fn(&mut MainView, u64, &mut Context<MainView>)| {
            let main = self.main.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                main.update(cx, |m, cx| f(m, id, cx)).ok();
            }
        };
        let shortcut = if learning {
            tr("Pulsa una tecla…", "Press a key…").to_string()
        } else {
            keys.clone().unwrap_or_else(|| tr("Asignar tecla", "Set key").into())
        };
        h_flex()
            .gap_2()
            .py_1p5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                Button::new(("sound-test", key))
                    .small()
                    .icon(lucide(if playing { "square" } else { "play" }))
                    .map(|b| if playing { b.primary() } else { b.secondary() })
                    .tooltip(if playing { tr("Parar", "Stop") } else { tr("Reproducir", "Play") })
                    .on_click(on(|m, id, cx| m.toggle_sound(id, cx))),
            )
            .child(div().flex_1().min_w_0().child(Input::new(&row.name).small()))
            .child(lucide("volume-2").small().text_color(theme.muted_foreground))
            .child(div().w(px(110.)).flex_none().child(Slider::new(&row.volume)))
            .child(
                Button::new(("sound-key", key))
                    .small()
                    .w(px(140.))
                    .map(|b| if learning { b.primary() } else { b.outline() })
                    .label(shortcut)
                    .on_click(on(|m, id, cx| m.learn_hotkey_for(MouseAction::PlaySound(id), cx))),
            )
            .child(
                Button::new(("sound-key-clear", key))
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .tooltip(tr("Quitar la tecla", "Remove the key"))
                    .when(keys.is_none(), |b| b.invisible())
                    .on_click(on(|m, id, cx| m.clear_hotkeys_for(MouseAction::PlaySound(id), cx))),
            )
            .child(
                Button::new(("sound-remove", key))
                    .ghost()
                    .small()
                    .icon(IconName::Delete)
                    .tooltip(tr("Quitar de la lista (el archivo no se borra)", "Remove from the list (the file isn't deleted)"))
                    .on_click(on(|m, id, cx| m.remove_sound(id, cx))),
            )
    }
}

impl Render for SoundsEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(main) = self.main.upgrade() else { return v_flex() };
        let sounds = main.read(cx).config.audio.sounds.clone();
        self.sync(&sounds, window, cx);
        let m = main.read(cx);
        let hear = m.config.audio.hear_sounds;
        let taken = m.tools.learn_taken;
        let muted = cx.theme().muted_foreground;
        let rows: Vec<Div> =
            sounds.iter().filter_map(|s| self.rows.iter().find(|row| row.id == s.id)).map(|row| self.row(row, m, cx)).collect();
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        Button::new("sound-add")
                            .debug_selector(|| "sound-add".into())
                            .outline()
                            .small()
                            .icon(IconName::Plus)
                            .label(tr("Añadir sonidos", "Add sounds"))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.pick(window, cx))),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .child(tr("Oírlos yo también", "Hear them myself"))
                            .child(Switch::new("sounds-hear").checked(hear).on_change({
                                let main = self.main.clone();
                                move |on: &bool, _, cx| {
                                    main.update(cx, |m, cx| {
                                        m.config.audio.hear_sounds = *on;
                                        m.audio_changed(cx);
                                    })
                                    .ok();
                                }
                            })),
                    ),
            )
            .when(sounds.is_empty(), |el| {
                el.child(div().py_4().text_sm().text_color(muted).child(tr(
                    "Añade aplausos, risas o cortinillas en MP3, WAV, M4A o FLAC. Suenan en el directo con un clic en el mezclador o con una tecla, también con el juego delante.",
                    "Add applause, laughs or stingers as MP3, WAV, M4A or FLAC. They play on stream with a click in the mixer or with a key, even with the game in front.",
                )))
            })
            .when(!rows.is_empty(), |el| el.child(v_flex().max_h(px(420.)).children(rows).overflow_y_scrollbar()))
            .when(taken, |el| {
                el.child(div().text_xs().text_color(palette::warn()).child(tr(
                    "Esa tecla ya tiene otra acción. Cámbiala en Ajustes → Atajos y ratón o elige otra.",
                    "That key already has another action. Change it in Settings → Hotkeys and mouse or pick another one.",
                )))
            })
            .child(div().text_xs().text_color(muted).child(tr(
                "Repetir la tecla vuelve a empezar el sonido. Suena hasta cinco minutos de cada archivo. Para cortarlos todos hay una acción en Ajustes → Atajos y ratón.",
                "Pressing the key again restarts the sound. Up to five minutes of each file play. There's an action to stop them all in Settings → Hotkeys and mouse.",
            )))
    }
}
