//! Ajustes → Audio: atenuación al hablar.

use super::*;

type Main = Entity<MainView>;

impl SettingsView {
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
