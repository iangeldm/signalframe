//! Ajustes → Escenas y juego, y Ajustes → Atajos.

use super::*;
use crate::config::{REPLAY_SECONDS, Sound, duration_label};
use crate::ui::{dialogs, main_view::combo_name};

type Main = Entity<MainView>;

/// Lo que puede hacer un atajo de teclado: lo de los botones del ratón y,
/// además, lo que pide pulsar a propósito.
fn hotkey_actions(scenes: &[(u64, String)], sounds: &[Sound]) -> Vec<(String, MouseAction)> {
    let mut out = vec![(tr("Pulsar para hablar", "Push to talk").to_string(), MouseAction::PushToTalk)];
    out.extend(mouse_actions(scenes, sounds));
    out.extend([
        (tr("Iniciar o detener la transmisión", "Start or stop streaming").into(), MouseAction::ToggleStream),
        (tr("Iniciar o detener la grabación", "Start or stop recording").into(), MouseAction::ToggleRecord),
        (tr("Pausar o reanudar la grabación", "Pause or resume recording").into(), MouseAction::ToggleRecordPause),
    ]);
    out
}

fn scene_options(scenes: &[(u64, String)]) -> Vec<(String, u64)> {
    scenes.iter().map(|(id, name)| (name.clone(), *id)).collect()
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
                    hotkey_actions(&scenes, &m.config.audio.sounds).into_iter().map(|(label, action)| (label, (ix, action))).collect();
                if !options.iter().any(|(_, option)| *option == current) {
                    options.push((tr("Ya no existe (no hace nada)", "No longer exists (does nothing)").into(), current));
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

    pub(super) fn live_tab(&self, cx: &mut Context<Self>) -> Div {
        let main: &Main = &self.main;
        let scenes = self.scene_names(cx);
        let m = main.read(cx);
        let auto = m.config.auto_scenes.clone();
        let game_mode = m.config.game_mode;
        let break_scene = m.break_scene();
        let apps: Vec<String> = self
            .apps
            .iter()
            .filter(|app| !auto.rules.iter().any(|rule| rule.app.eq_ignore_ascii_case(app)))
            .cloned()
            .collect();
        let cx: &App = cx;
        let mut rows = vec![row(
            tr("Cambiar de escena según la aplicación", "Switch scene by app"),
            Some(tr(
                "Al pasar a una aplicación de la lista se pone su escena. Si luego eliges otra a mano, se respeta.",
                "Switching to an app on the list puts its scene on. If you then pick another by hand, it stays.",
            )),
            Switch::new("auto-scenes").checked(auto.enabled).on_change(on(main, |m, on: &bool, _, cx| {
                m.config.auto_scenes.enabled = *on;
                m.settings_changed(cx);
            })),
            cx,
        )];
        rows.extend(auto.rules.iter().enumerate().map(|(ix, rule)| {
            let options = scene_options(&scenes).into_iter().map(|(name, id)| (name, (ix, id))).collect();
            let scene = choice(("auto-scene", ix), main, options, (ix, rule.scene), !auto.enabled, |m, (ix, scene), cx| {
                if let Some(rule) = m.config.auto_scenes.rules.get_mut(ix) {
                    rule.scene = scene;
                    m.settings_changed(cx);
                }
            });
            let remove = Button::new(("auto-scene-del", ix))
                .ghost()
                .small()
                .icon(IconName::Delete)
                .tooltip(tr("Quitar la regla", "Remove the rule"))
                .on_click(on(main, move |m, _: &ClickEvent, _, cx| {
                    if ix < m.config.auto_scenes.rules.len() {
                        m.config.auto_scenes.rules.remove(ix);
                        m.settings_changed(cx);
                    }
                }));
            row(rule.app.clone(), None, h_flex().gap_1().child(scene).child(remove), cx)
        }));
        let add_options: Vec<(String, String)> = apps.into_iter().map(|app| (app.clone(), app)).collect();
        rows.push(row(
            tr("Añadir una aplicación abierta", "Add an open app"),
            None,
            choice("auto-scene-add", main, add_options, String::new(), !auto.enabled, |m, app, cx| m.add_auto_scene(app, cx)),
            cx,
        ));
        let mut break_options = scene_options(&scenes).into_iter().map(|(name, id)| (name, Some(id))).collect::<Vec<_>>();
        break_options.insert(0, (tr("Crear «Ahora vuelvo»", "Create “Be right back”").into(), None));
        v_flex()
            .gap_6()
            .child(group(
                tr("Rendimiento", "Performance"),
                [row(
                    tr("Modo juego", "Game mode"),
                    Some(tr(
                        "Con un juego a pantalla completa, el preview baja a 5 fps para dejarle la GPU. La emisión y la grabación no cambian.",
                        "With a fullscreen game, the preview drops to 5 fps to leave the GPU to it. Streaming and recording don't change.",
                    )),
                    Switch::new("game-mode").checked(game_mode).on_change(on(main, |m, on: &bool, _, cx| {
                        m.config.game_mode = *on;
                        m.settings_changed(cx);
                    })),
                    cx,
                )],
                cx,
            ))
            .child(group(
                tr("Pausa", "Break"),
                [row(
                    tr("Escena de descanso", "Break scene"),
                    Some(tr(
                        "El botón Pausa pasa a esta escena y silencia el micro; al volver lo deja como estaba.",
                        "The Break button switches to this scene and mutes the mic; coming back restores both.",
                    )),
                    choice("break-scene", main, break_options, break_scene, false, |m, scene, cx| {
                        m.config.break_scene = scene;
                        m.settings_changed(cx);
                    }),
                    cx,
                )],
                cx,
            ))
            .child(group(tr("Escenas automáticas", "Automatic scenes"), rows, cx))
    }

    pub(super) fn replay_group(&self, cx: &App) -> Div {
        let main: &Main = &self.main;
        let config = &main.read(cx).config;
        let replay = config.replay;
        let memory = dialogs::replay_memory(config, replay.seconds);
        let custom = (!REPLAY_SECONDS.contains(&replay.seconds)).then_some(replay.seconds);
        let seconds = REPLAY_SECONDS.into_iter().chain(custom).map(|s| (duration_label(s), s)).collect();
        group(
            tr("Repetición instantánea", "Instant replay"),
            [
                row(
                    tr("Duración", "Length"),
                    Some(tr(
                        "Lo último que ha pasado se guarda en memoria, ya codificado, hasta que pulses Guardar.",
                        "The last moments stay in memory, already encoded, until you press Save.",
                    )),
                    h_flex()
                        .gap_2()
                        .child(choice("replay-seconds", main, seconds, replay.seconds, false, |m, s, cx| m.set_replay_seconds(s, cx)))
                        .child(
                            Button::new("replay-other").small().outline().label(tr("Otra…", "Other…")).on_click(on(
                                main,
                                |m, _: &ClickEvent, window, cx| dialogs::replay_length(m, window, cx),
                            )),
                        ),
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
        .child(footnote(memory, cx))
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

    /// Copia de la configuración e importación de OBS.
    pub(super) fn config_group(&self, cx: &mut Context<Self>) -> Div {
        let live = self.main.read(cx).is_live();
        let export = Button::new("config-export").white().small().label(tr("Guardar copia…", "Save a copy…")).on_click(cx.listener(
            |this, _: &ClickEvent, window, cx| {
                let dir = crate::ui::pick_path(cx, true, tr("Guardar aquí", "Save here"));
                let config = this.main.read(cx).config.clone();
                cx.spawn_in(window, async move |_, cx| {
                    let Some(dir) = dir.await else { return };
                    let name = format!("SignalFrame-{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S"));
                    let path = dir.join(name);
                    let result = serde_json::to_vec_pretty(&config)
                        .map_err(anyhow::Error::from)
                        .and_then(|data| Ok(std::fs::write(&path, data)?));
                    cx.update(|window, cx| {
                        let notification = match result {
                            Ok(()) => Notification::success(path.to_string_lossy().to_string())
                                .title(tr("Copia guardada", "Copy saved")),
                            Err(e) => Notification::error(format!("{e:#}"))
                                .title(tr("No se pudo guardar la copia", "Couldn't save the copy")),
                        };
                        window.push_notification(notification, cx);
                    })
                    .ok();
                })
                .detach();
            },
        ));
        let restore = Button::new("config-restore").white().small().disabled(live).label(tr("Restaurar…", "Restore…")).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| {
                let file = crate::ui::pick_path(cx, false, tr("Restaurar", "Restore"));
                let load = async move {
                    let path = file.await?;
                    let read = || -> anyhow::Result<Config> { Ok(serde_json::from_slice(&std::fs::read(&path)?)?) };
                    Some(read().map(|config| (config, Vec::new())))
                };
                this.load_config(load, window, cx);
            }),
        );
        let obs = Button::new("config-obs").white().small().disabled(live).label(tr("Importar de OBS", "Import from OBS")).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| {
                let base = this.main.read(cx).config.clone();
                let import = cx.background_spawn(async move {
                    crate::obs_import::import(&crate::obs_import::default_dir(), &base, &crate::obs_import::System)
                });
                this.load_config(async move { Some(import.await.map(|i| (i.config, i.notes))) }, window, cx);
            }),
        );
        let pack = Button::new("package-save").white().small().label(tr("Exportar…", "Export…")).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| crate::ui::package::export(this.main.clone(), window, cx)),
        );
        let unpack = Button::new("package-load").white().small().disabled(live).label(tr("Importar…", "Import…")).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| crate::ui::package::import(this.main.clone(), window, cx)),
        );
        let cx: &App = cx;
        group(
            tr("Configuración", "Configuration"),
            [
                row(
                    tr("Llevar todo a otro PC", "Move everything to another PC"),
                    Some(tr(
                        "Un solo archivo con los ajustes, las escenas y sus imágenes, vídeos y sonidos. Las claves, sólo con contraseña.",
                        "A single file with your settings, scenes and their images, videos and sounds. Keys only with a password.",
                    )),
                    h_flex().gap_2().child(pack).child(unpack),
                    cx,
                ),
                row(
                    tr("Copia de seguridad", "Backup"),
                    Some(tr(
                        "Escenas, audio, atajos y destinos. Las claves van cifradas y sólo se pueden leer en este usuario de Windows.",
                        "Scenes, audio, hotkeys and destinations. Keys are encrypted and can only be read by this Windows user.",
                    )),
                    h_flex().gap_2().child(export).child(restore),
                    cx,
                ),
                row(
                    tr("Traer lo de OBS Studio", "Bring your OBS Studio setup"),
                    Some(tr(
                        "Sustituye las escenas por las del perfil activo de OBS y añade sus destinos. Antes se guarda una copia.",
                        "Replaces the scenes with those of the active OBS profile and adds its destinations. A copy is saved first.",
                    )),
                    obs,
                    cx,
                ),
            ],
            cx,
        )
    }

    /// Aplica la configuración que dé `load` (`None`: cancelado), con una copia antes de la actual.
    fn load_config(
        &mut self,
        load: impl Future<Output = Option<anyhow::Result<(Config, Vec<String>)>>> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let main = self.main.clone();
        cx.spawn_in(window, async move |_, cx| {
            let Some(loaded) = load.await else { return };
            cx.update(|window, cx| {
                let applied = loaded.and_then(|(config, notes)| {
                    main.update(cx, |m, cx| m.swap_config(config, false, window, cx))?;
                    Ok(notes)
                });
                match applied {
                    Ok(notes) => {
                        // Los campos de Ajustes muestran lo anterior: se cierra.
                        window.close_dialog(cx);
                        let text = if notes.is_empty() {
                            tr("Todo está en su sitio.", "Everything is in place.").to_string()
                        } else {
                            for note in &notes {
                                log::info!("Importación: {note}");
                            }
                            let more = notes.len().saturating_sub(4);
                            let mut text = notes[..notes.len().min(4)].join("\n");
                            if more > 0 {
                                text.push_str(&trf!("\n… y {more} avisos más en el registro", "\n… and {more} more notes in the log"));
                            }
                            text
                        };
                        let title = tr("Configuración aplicada", "Configuration applied");
                        window.push_notification(Notification::success(text).title(title), cx);
                    }
                    Err(e) => {
                        let title = tr("No se pudo aplicar la configuración", "Couldn't apply the configuration");
                        window.push_notification(Notification::error(format!("{e:#}")).title(title), cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }
}
