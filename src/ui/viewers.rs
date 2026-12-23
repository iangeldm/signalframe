//! Espectadores en directo: el total y los de cada plataforma.

use super::main_view::{MainView, Viewers, format_count};
use super::palette;
use crate::config::Platform;
use crate::i18n::tr;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// Los de cada plataforma que se enseña; `None` si no ha contestado.
pub type Shown = Vec<(Platform, Option<u64>)>;

/// Se enseña lo que informe cualquier plataforma y, además, las que deberían
/// informar (`expected`) aunque no lo hagan.
pub fn shown(viewers: Viewers, expected: impl Fn(Platform) -> bool) -> Shown {
    [(Platform::Twitch, viewers.twitch), (Platform::YouTube, viewers.youtube), (Platform::Kick, viewers.kick)]
        .into_iter()
        .filter(|(platform, count)| count.is_some() || expected(*platform))
        .collect()
}

impl MainView {
    /// Las que emiten ahora y además tienen cuenta o canal del que leerlos.
    pub fn viewers_shown(&self, cx: &App) -> Shown {
        let streaming = self.engine.is_streaming();
        shown(self.viewers, |platform| {
            streaming
                && self.config.destinations.iter().any(|d| d.enabled && d.platform == platform)
                && match platform {
                    Platform::Twitch => self.twitch.read(cx).user.is_some(),
                    Platform::YouTube => self.youtube.read(cx).channel.is_some(),
                    Platform::Kick => self.kick.read(cx).reading.is_some(),
                    _ => false,
                }
        })
    }
}

/// Suma de las que han contestado; `None` si no lo ha hecho ninguna.
fn total(shown: &Shown) -> Option<u64> {
    shown.iter().filter_map(|(_, count)| *count).reduce(|a, b| a + b)
}

/// Número corto para sitios estrechos: «9.999», «12,3 K», «1,2 M».
pub fn short(count: Option<u64>) -> String {
    let Some(n) = count else { return "—".into() };
    let (unit, name) = match n {
        0..=9_999 => return format_count(n),
        10_000..=999_999 => (1_000, "K"),
        _ => (1_000_000, "M"),
    };
    // Hacia abajo: nunca se enseñan más de los que hay.
    let tenths = n * 10 / unit;
    let point = if crate::i18n::is_english() { '.' } else { ',' };
    format!("{}{point}{} {name}", tenths / 10, tenths % 10)
}

fn long(count: Option<u64>) -> String {
    count.map_or_else(|| tr("sin datos", "no data").into(), format_count)
}

/// Total y desglose para la barra superior. Con una sola plataforma basta su número.
pub fn summary(shown: Shown, cx: &App) -> Option<AnyElement> {
    if shown.is_empty() {
        return None;
    }
    let muted = cx.theme().muted_foreground;
    let several = shown.len() > 1;
    let parts = shown.iter().map(|(platform, count)| {
        h_flex()
            .gap_1()
            .when(several, |el| el.text_color(muted))
            .child(super::platform_logo_sized(*platform, 12., muted))
            .child(short(*count))
    });
    let mut tip = trf!("Espectadores en directo: {}", "Live viewers: {}", long(total(&shown)));
    for (platform, count) in &shown {
        tip.push_str(&format!("\n{}: {}", platform.label(), long(*count)));
    }
    Some(
        h_flex()
            .id("viewers")
            .debug_selector(|| "viewers".into())
            .flex_none()
            .h(px(22.))
            .px_2()
            .gap_2()
            .rounded(px(6.))
            .bg(palette::row_hover())
            .text_xs()
            .child(Icon::new(IconName::Eye).xsmall().text_color(muted))
            .when(several, |el| el.child(div().font_semibold().child(short(total(&shown)))))
            .children(parts)
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn silent_platforms_are_shown_without_counting_them() {
        let viewers = Viewers { twitch: Some(120), youtube: None, kick: Some(30) };
        let all = shown(viewers, |p| p != Platform::Kick);
        assert_eq!(all, [(Platform::Twitch, Some(120)), (Platform::YouTube, None), (Platform::Kick, Some(30))]);
        assert_eq!(total(&all), Some(150));
        assert_eq!(shown(viewers, |_| false).len(), 2, "sin emitir allí, no se echa en falta");
        assert_eq!(total(&vec![(Platform::Twitch, None)]), None, "ninguna contesta: no es un cero");
        assert!(shown(Viewers::default(), |_| false).is_empty());
    }

    #[test]
    fn short_numbers_never_round_up() {
        for (n, text) in [(0, "0"), (9_999, "9.999"), (12_399, "12,3 K"), (999_999, "999,9 K"), (1_250_000, "1,2 M")] {
            assert_eq!(short(Some(n)), text);
        }
        assert_eq!(short(None), "—");
    }
}
