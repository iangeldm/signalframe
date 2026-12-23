//! Ajustes: los grupos de repetición y atenuación.

use super::*;

type Main = Entity<MainView>;

impl SettingsView {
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
