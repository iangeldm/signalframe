//! Piezas de las secciones de Ajustes: grupos, filas y notas. Todas miran la
//! búsqueda en curso: con ella, un grupo sólo enseña las filas que coinciden y
//! lo demás se esconde, así que cada ajuste se encuentra y se cambia ahí mismo.

use super::*;
use std::cell::{Cell, RefCell};

thread_local! {
    /// Palabras que se buscan mientras se construyen las secciones; vacío, sin búsqueda.
    static QUERY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Filas que han coincidido.
    static MATCHES: Cell<usize> = const { Cell::new(0) };
}

/// Minúsculas y sin tildes: «vídeo», «Video» y «VÍDEO» son lo mismo.
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Construye una sección mostrando sólo lo que contenga todas las palabras de
/// `query`. Devuelve también cuántas filas coinciden.
pub(super) fn filtered<R>(query: &str, build: impl FnOnce() -> R) -> (R, usize) {
    QUERY.set(fold(query).split_whitespace().map(Into::into).collect());
    MATCHES.set(0);
    let built = build();
    QUERY.take();
    (built, MATCHES.get())
}

pub(super) fn searching() -> bool {
    QUERY.with_borrow(|query| !query.is_empty())
}

fn matches(text: &str) -> bool {
    let text = fold(text);
    QUERY.with_borrow(|query| query.iter().all(|word| text.contains(word)))
}

/// Una fila con el texto por el que se encuentra.
pub(super) struct Row {
    text: String,
    element: AnyElement,
}

impl Row {
    pub(super) fn new(text: impl Into<String>, element: impl IntoElement) -> Self {
        Self { text: text.into(), element: element.into_any_element() }
    }
}

/// Título de un grupo de ajustes, en mayúsculas sobre su tarjeta.
pub(super) fn group_title(title: &'static str, cx: &App) -> Div {
    div().px_1().text_xs().font_semibold().text_color(cx.theme().foreground).child(title.to_uppercase())
}

/// Un bloque de fondo por ajuste, sin bordes: los separa el hueco.
fn card(rows: impl IntoIterator<Item = Row>, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap(px(2.))
        .children(rows.into_iter().map(|row| div().rounded(theme.radius).bg(palette::panel()).child(row.element)))
}

/// Grupo de ajustes: su título y la tarjeta con sus filas.
pub(super) fn group(title: &'static str, rows: impl IntoIterator<Item = Row>, cx: &App) -> Div {
    group_with(title, group_title(title, cx), rows, cx)
}

/// Grupo con una cabecera propia; `title` es sólo para la búsqueda.
pub(super) fn group_with(title: &'static str, header: Div, rows: impl IntoIterator<Item = Row>, cx: &App) -> Div {
    let mut rows: Vec<Row> = rows.into_iter().collect();
    if searching() {
        rows.retain(|row| matches(&format!("{title} {}", row.text)));
        if rows.is_empty() {
            // Escondido con lo que se le añada después (notas, botones).
            return div().hidden();
        }
        MATCHES.set(MATCHES.get() + rows.len());
    }
    v_flex().gap_2().child(header).child(card(rows, cx))
}

/// Ajustes que casi nadie necesita tocar, plegados. `summary`: lo que hay puesto,
/// para saberlo sin abrirlos. Una búsqueda los enseña siempre.
pub(super) fn advanced(
    id: &'static str,
    open: bool,
    summary: String,
    rows: impl IntoIterator<Item = Row>,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let title = tr("Avanzado", "Advanced");
    if searching() {
        return group(title, rows, cx);
    }
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let header = h_flex()
        .id(id)
        .debug_selector(move || id.into())
        .px_4()
        .h(px(44.))
        .gap_2()
        .rounded(theme.radius)
        .bg(palette::panel())
        .cursor_pointer()
        .hover(|s| s.bg(palette::row_hover()))
        .on_click(toggle)
        .child(lucide(if open { "chevron-down" } else { "chevron-right" }).size(px(16.)).text_color(muted))
        .child(div().flex_1().text_sm().child(title))
        .when(!open, |el| el.child(div().min_w_0().truncate().text_xs().text_color(muted).child(summary)));
    v_flex().gap(px(2.)).child(header).when(open, |el| el.child(card(rows, cx)))
}

/// Fila de un ajuste: el nombre y su explicación a la izquierda, el control a la derecha.
pub(super) fn row(label: impl Into<SharedString>, hint: Option<&'static str>, control: impl IntoElement, cx: &App) -> Row {
    let label = label.into();
    let text = format!("{label} {}", hint.unwrap_or_default());
    Row::new(
        text,
        h_flex()
            .gap_6()
            .px_4()
            .py_3()
            .min_h(px(52.))
            .child(row_label(label, hint, cx).flex_1())
            .child(h_flex().flex_none().max_w(px(340.)).justify_end().child(control)),
    )
}

/// Fila de un ajuste con un control ancho (una ruta, por ejemplo): va debajo del nombre.
pub(super) fn row_stacked(label: impl Into<SharedString>, hint: Option<&'static str>, control: impl IntoElement, cx: &App) -> Row {
    let label = label.into();
    let text = format!("{label} {}", hint.unwrap_or_default());
    Row::new(text, v_flex().gap_2p5().px_4().py_3().child(row_label(label, hint, cx)).child(control))
}

/// Fila que sólo dice algo (una lista vacía).
pub(super) fn row_note(text: &'static str, cx: &App) -> Row {
    Row::new(text, div().px_4().py_3().text_sm().text_color(cx.theme().muted_foreground).child(text))
}

fn row_label(label: SharedString, hint: Option<&'static str>, cx: &App) -> Div {
    v_flex()
        .min_w_0()
        .gap_0p5()
        .child(div().text_sm().child(label))
        .when_some(hint, |el, hint| el.child(div().text_xs().text_color(cx.theme().muted_foreground).child(hint)))
}

/// Nota bajo un grupo. En una búsqueda sobra.
pub(super) fn footnote(text: impl Into<SharedString>, cx: &App) -> Div {
    div().px_1().text_xs().text_color(cx.theme().muted_foreground).when(searching(), |el| el.hidden()).child(text.into())
}

/// Aviso destacado.
pub(super) fn notice(text: &'static str, cx: &App) -> Div {
    h_flex()
        .gap_2()
        .px_3()
        .py_2p5()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(palette::warn().opacity(0.25))
        .bg(palette::warn().opacity(0.08))
        .text_color(palette::warn())
        .text_xs()
        .when(searching(), |el| el.hidden())
        .child(Icon::new(IconName::TriangleAlert).size(px(14.)).flex_none())
        .child(div().flex_1().child(text))
}

#[cfg(test)]
mod tests {
    use super::{filtered, matches, searching};

    #[core::prelude::v1::test]
    fn the_search_ignores_accents_case_and_word_order() {
        let found = |query: &str, text: &str| filtered(query, || matches(text)).0;
        assert!(found("video", "Bitrate de VÍDEO"));
        assert!(found("VÍDEO bitrate", "Bitrate de video"));
        assert!(!found("bitrate audio", "Bitrate de vídeo"));
        assert!(found("  ", "cualquier cosa"));
        assert!(!searching(), "no queda nada buscando al terminar");
    }
}
