//! Ajustes → Atajos y los grupos de repetición y atenuación.

use super::*;
use crate::ui::main_view::combo_name;

type Main = Entity<MainView>;

/// Lo que puede hacer un atajo de teclado: lo de los botones del ratón y,
/// además, lo que pide pulsar a propósito.
fn hotkey_actions(scenes: &[(u64, String)]) -> Vec<(String, MouseAction)> {
    let mut out = vec![(tr("Pulsar para hablar", "Push to talk").to_string(), MouseAction::PushToTalk)];
    out.extend(mouse_actions(scenes));
    out.extend([
        (tr("Iniciar o detener la transmisión", "Start or stop streaming").into(), MouseAction::ToggleStream),
        (tr("Iniciar o detener la grabación", "Start or stop recording").into(), MouseAction::ToggleRecord),
    ]);
    out
}

impl SettingsView {
    fn scene_names(&self, cx: &App) -> Vec<(u64, String)> {
        self.main.read(cx).config.scenes.iter().map(|s| (s.id, s.name.clone())).collect()
    }

    pub(super) fn hotkeys_tab(&self, cx: &mut Context<Self>) -> Div {
        let main: &Main = &self.main;
        let scenes = self.scene_names(cx);
        let m = main.read(cx);
        let hotkeys = m.config.hotkeys.clone();
        let learning = m.tools.learning;
        let push_to_talk = m.config.audio.push_to_talk;
        let cx: &App = cx;
        let mut rows: Vec<AnyElement> = hotkeys
            .iter()
            .enumerate()
            .map(|(ix, hotkey)| {
                let keys = hotkey.keys;
                let current = (ix, hotkey.action);
                let mut options: Vec<(String, (usize, MouseAction))> =
                    hotkey_actions(&scenes).into_iter().map(|(label, action)| (label, (ix, action))).collect();
                if !options.iter().any(|(_, option)| *option == current) {
                    options.push((tr("Escena borrada (no hace nada)", "Deleted scene (does nothing)").into(), current));
                }
                let remove = Button::new(("hotkey-remove", ix))
                    .ghost()
                    .small()
                    .icon(IconName::Delete)
                    .tooltip(tr("Quitar este atajo", "Remove this hotkey"))
                    .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.remove_hotkey(keys, cx)));
                let action = choice(("hotkey-action", ix), main, options, current, false, |m, (ix, action), cx| {
                    if let Some(keys) = m.config.hotkeys.get(ix).map(|h| h.keys) {
                        m.set_hotkey_action(keys, action, cx);
                    }
                });
                row(combo_name(keys), None, h_flex().gap_1().child(action).child(remove), cx)
            })
            .collect();
        if learning {
            let cancel = Button::new("hotkey-cancel")
                .white()
                .small()
                .label(tr("Cancelar", "Cancel"))
                .on_click(on(main, |m, _: &ClickEvent, _, cx| m.learn_hotkey(false, cx)));
            rows.push(row(tr("Pulsa la tecla o la combinación…", "Press the key or the combination…"), None, cancel, cx));
        } else if rows.is_empty() {
            rows.push(
                div()
                    .px_4()
                    .py_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr("Todavía no hay atajos.", "No hotkeys yet."))
                    .into_any_element(),
            );
        }
        let talk_key = hotkeys.iter().any(|h| h.action == MouseAction::PushToTalk);
        v_flex()
            .gap_6()
            .child(
                group(tr("Atajos globales", "Global hotkeys"), rows, cx)
                    .child(footnote(
                        tr(
                            "Funcionan con cualquier juego o aplicación delante, sin añadir retardo. La tecla también le llega al juego: elige una que no use.",
                            "They work with any game or app in front, without adding latency. The key also reaches the game: pick one it doesn't use.",
                        ),
                        cx,
                    ))
                    .when(!learning, |el| {
                        el.child(
                            h_flex().pt_1().child(
                                Button::new("hotkey-add")
                                    .white()
                                    .small()
                                    .icon(IconName::Plus)
                                    .label(tr("Añadir atajo", "Add hotkey"))
                                    .on_click(on(main, |m, _: &ClickEvent, _, cx| m.learn_hotkey(true, cx))),
                            ),
                        )
                    }),
            )
            .child(
                group(
                    tr("Pulsar para hablar", "Push to talk"),
                    [row(
                        tr("El micro sólo se oye con la tecla pulsada", "The mic is only heard while holding the key"),
                        Some(tr("Asigna arriba la acción «Pulsar para hablar».", "Assign the “Push to talk” action above.")),
                        Switch::new("push-to-talk").checked(push_to_talk).on_change(on(main, |m, on: &bool, _, cx| {
                            m.config.audio.push_to_talk = *on;
                            m.audio_changed(cx);
                        })),
                        cx,
                    )],
                    cx,
                )
                .when(push_to_talk && !talk_key, |el| {
                    el.child(notice(
                        tr(
                            "No hay ninguna tecla asignada a «Pulsar para hablar»: el micro no se oirá.",
                            "No key is assigned to “Push to talk”: the mic won't be heard.",
                        ),
                        cx,
                    ))
                }),
            )
    }

    pub(super) fn replay_group(&self, cx: &App) -> Div {
        let main: &Main = &self.main;
        let replay = main.read(cx).config.replay;
        let seconds = crate::config::REPLAY_SECONDS.map(|s| {
            let label = if s < 60 { format!("{s} s") } else { format!("{} min", s / 60) };
            (label, s)
        });
        group(
            tr("Repetición instantánea", "Instant replay"),
            [
                row(
                    tr("Duración", "Length"),
                    Some(tr(
                        "Lo último que ha pasado se guarda en memoria, ya codificado, hasta que pulses Guardar.",
                        "The last moments stay in memory, already encoded, until you press Save.",
                    )),
                    choice("replay-seconds", main, seconds.to_vec(), replay.seconds, false, |m, s, cx| m.set_replay_seconds(s, cx)),
                    cx,
                ),
                row(
                    tr("Activarla al emitir o grabar", "Turn it on when streaming or recording"),
                    Some(tr(
                        "Aprovecha el vídeo del directo: no añade carga al codificador.",
                        "It reuses the stream's video: no extra encoder load.",
                    )),
                    Switch::new("replay-auto").checked(replay.auto).on_change(on(main, |m, on: &bool, _, cx| {
                        m.config.replay.auto = *on;
                        m.settings_changed(cx);
                    })),
                    cx,
                ),
            ],
            cx,
        )
    }

    pub(super) fn ducking_group(&self, cx: &App) -> Div {
        let main: &Main = &self.main;
        let ducking = main.read(cx).config.audio.ducking;
        let levels = |values: &[i32], unit: &str| values.iter().map(|v| (format!("{v} {unit}"), *v)).collect::<Vec<_>>();
        group(
            tr("Bajar el juego al hablar", "Lower the game while talking"),
            [
                row(
                    tr("Atenuación automática", "Automatic ducking"),
                    Some(tr(
                        "El sonido del sistema y de las aplicaciones baja mientras hablas y vuelve solo.",
                        "System and app sound drops while you talk and comes back on its own.",
                    )),
                    Switch::new("ducking").checked(ducking.enabled).on_change(on(main, |m, on: &bool, _, cx| {
                        m.config.audio.ducking.enabled = *on;
                        m.audio_changed(cx);
                    })),
                    cx,
                ),
                row(
                    tr("Cuánto baja", "How much it drops"),
                    None,
                    choice(
                        "ducking-amount",
                        main,
                        levels(&[3, 6, 9, 12, 18, 24], "dB"),
                        ducking.amount_db.round() as i32,
                        !ducking.enabled,
                        |m, db, cx| {
                            m.config.audio.ducking.amount_db = db as f32;
                            m.audio_changed(cx);
                        },
                    ),
                    cx,
                ),
                row(
                    tr("Actúa con la voz por encima de", "Kicks in with your voice above"),
                    None,
                    choice(
                        "ducking-threshold",
                        main,
                        levels(&[-50, -45, -40, -35, -30, -25, -20], "dB"),
                        ducking.threshold_db.round() as i32,
                        !ducking.enabled,
                        |m, db, cx| {
                            m.config.audio.ducking.threshold_db = db as f32;
                            m.audio_changed(cx);
                        },
                    ),
                    cx,
                ),
            ],
            cx,
        )
    }
}
