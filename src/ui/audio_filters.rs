//! Diálogos del mezclador: los filtros de una entrada y añadir entradas nuevas
//! (el sonido de una aplicación u otro micrófono).

use super::main_view::MainView;
use super::{lucide, palette};
use crate::config::{AudioFilter, AudioInputId, ExtraAudioKind, FilterPreset, FilterSlot};
use crate::engine::devices;
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// Nombre de una entrada del mezclador.
fn input_name(m: &MainView, input: AudioInputId) -> String {
    match input {
        AudioInputId::Mic => tr("Micrófono", "Microphone").into(),
        AudioInputId::System => tr("Audio del sistema", "System audio").into(),
        AudioInputId::Extra(id) => {
            m.config.audio.extras.iter().find(|e| e.id == id).map(|e| e.name.clone()).unwrap_or_default()
        }
    }
}

pub fn open(m: &mut MainView, input: AudioInputId, window: &mut Window, cx: &mut Context<MainView>) {
    let title = trf!("Filtros · {}", "Filters · {}", input_name(m, input));
    let filters = m.config.audio.filters(input).to_vec();
    let main = cx.entity().downgrade();
    let editor = cx.new(|cx| {
        let mut editor = FilterEditor { main, input, filters, listening: false, sliders: Vec::new(), _subs: Vec::new() };
        editor.rebuild(cx);
        // Al cerrar el diálogo se deja de oír.
        cx.on_release(|this: &mut FilterEditor, cx| {
            if this.listening {
                this.main.update(cx, |m, _| m.engine.listen(None)).ok();
            }
        })
        .detach();
        editor
    });
    window.open_dialog(cx, move |dialog, _, _| dialog.title(title.clone()).w(px(560.)).child(editor.clone()));
}

struct FilterEditor {
    main: WeakEntity<MainView>,
    input: AudioInputId,
    /// Copia de los filtros de la entrada: sólo se editan desde aquí.
    filters: Vec<FilterSlot>,
    /// Se oye la entrada por los auriculares.
    listening: bool,
    /// Un deslizador por ajuste de cada filtro.
    sliders: Vec<Vec<Entity<SliderState>>>,
    _subs: Vec<Subscription>,
}

impl FilterEditor {
    /// Rehace los deslizadores tras añadir, quitar o mover filtros.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self._subs.clear();
        self.sliders.clear();
        for (ix, slot) in self.filters.clone().into_iter().enumerate() {
            let mut row = Vec::new();
            for (n, (param, value)) in slot.filter.params().into_iter().enumerate() {
                let slider = cx.new(|_| SliderState::new().min(param.min).max(param.max).step(param.step).default_value(value));
                self._subs.push(cx.subscribe(&slider, move |this: &mut Self, _, event: &SliderEvent, cx| {
                    let (SliderEvent::Change(v) | SliderEvent::Release(v)) = event;
                    let value = v.start();
                    if let Some(slot) = this.filters.get_mut(ix)
                        && let Some((_, target)) = slot.filter.params_mut().into_iter().nth(n)
                    {
                        *target = value;
                        this.apply(cx);
                    }
                }));
                row.push(slider);
            }
            self.sliders.push(row);
        }
        cx.notify();
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let (input, filters) = (self.input, self.filters.clone());
        self.main
            .update(cx, |m, cx| {
                if let Some(target) = m.config.audio.filters_mut(input) {
                    *target = filters;
                    m.audio_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    /// Se puede escuchar: los micrófonos. Lo que suena en el equipo ya se oye.
    fn can_listen(&self, cx: &App) -> bool {
        let Some(main) = self.main.upgrade() else { return false };
        let audio = &main.read(cx).config.audio;
        match self.input {
            AudioInputId::Mic => true,
            AudioInputId::System => false,
            AudioInputId::Extra(id) => {
                audio.extras.iter().any(|e| e.id == id && matches!(e.kind, ExtraAudioKind::Device { .. }))
            }
        }
    }

    fn toggle_listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = !self.listening;
        let input = wanted.then_some(self.input);
        self.listening = self.main.update(cx, |m, _| m.engine.listen(input)).unwrap_or(false);
        if wanted && !self.listening {
            window.push_notification(
                Notification::warning(tr(
                    "Activa la entrada en el mezclador para poder escucharla.",
                    "Enable the input in the mixer to listen to it.",
                )),
                cx,
            );
        }
        cx.notify();
    }

    /// Cambia la lista de filtros (no sus valores).
    fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Vec<FilterSlot>)) {
        f(&mut self.filters);
        self.apply(cx);
        self.rebuild(cx);
    }

    fn filter_card(&self, ix: usize, slot: &FilterSlot, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let last = self.filters.len() - 1;
        let header = h_flex()
            .gap_2()
            .child(Switch::new(("filter-on", ix)).small().checked(slot.enabled).on_change(cx.listener(
                move |this, on: &bool, _, cx| {
                    this.filters[ix].enabled = *on;
                    this.apply(cx);
                },
            )))
            .child(div().flex_1().text_sm().font_medium().child(slot.filter.label()))
            .child(
                Button::new(("filter-up", ix))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowUp)
                    .disabled(ix == 0)
                    .tooltip(tr("Aplicar antes", "Apply earlier"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.edit(cx, |f| f.swap(ix, ix - 1)))),
            )
            .child(
                Button::new(("filter-down", ix))
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowDown)
                    .disabled(ix == last)
                    .tooltip(tr("Aplicar después", "Apply later"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.edit(cx, |f| f.swap(ix, ix + 1)))),
            )
            .child(
                Button::new(("filter-del", ix))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Delete)
                    .tooltip(tr("Quitar el filtro", "Remove the filter"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.edit(cx, |f| {
                            f.remove(ix);
                        })
                    })),
            );
        let params = slot.filter.params().into_iter().zip(&self.sliders[ix]).map(|((param, value), slider)| {
            let text = if param.step < 1. { format!("{value:.1} {}", param.unit) } else { format!("{value:.0} {}", param.unit) };
            h_flex()
                .gap_3()
                .text_xs()
                .child(div().w(px(110.)).flex_none().text_color(theme.muted_foreground).child(param.label))
                .child(div().flex_1().child(Slider::new(slider).disabled(!slot.enabled)))
                .child(div().w(px(72.)).flex_none().text_right().child(text))
        });
        v_flex().gap_2().px_3().py_2p5().rounded(theme.radius).bg(palette::panel()).child(header).children(params)
    }
}

impl Render for FilterEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let add = {
            let weak = weak.clone();
            Button::new("filter-add").outline().small().icon(IconName::Plus).label(tr("Añadir filtro", "Add filter")).dropdown_menu(
                move |mut menu, _, _| {
                    for filter in AudioFilter::DEFAULTS {
                        let weak = weak.clone();
                        menu = menu.item(PopupMenuItem::new(filter.label()).on_click(move |_, _, cx| {
                            weak.update(cx, |this, cx| this.edit(cx, |f| f.push(filter.into()))).ok();
                        }));
                    }
                    menu
                },
            )
        };
        let presets = Button::new("filter-presets").ghost().small().label(tr("Preajustes", "Presets")).dropdown_caret(true).dropdown_menu(
            move |mut menu, _, _| {
                for preset in FilterPreset::ALL {
                    let weak = weak.clone();
                    menu = menu.item(PopupMenuItem::new(preset.label()).on_click(move |_, _, cx| {
                        weak.update(cx, |this, cx| this.edit(cx, |f| *f = preset.filters())).ok();
                    }));
                }
                menu
            },
        );
        let muted = cx.theme().muted_foreground;
        let empty = match self.input {
            AudioInputId::Mic => tr(
                "Sin filtros propios: se usa el procesado de voz de Ajustes → Audio. Prueba un preajuste.",
                "No filters of its own: it uses the voice processing in Settings → Audio. Try a preset.",
            ),
            _ => tr("Sin filtros: el sonido pasa tal cual.", "No filters: the sound goes through as is."),
        };
        v_flex()
            .gap_3()
            .child(h_flex().gap_2().child(add).child(presets).child(div().flex_1()).when(self.can_listen(cx), |el| {
                el.child(
                    Button::new("filter-listen")
                        .debug_selector(|| "filter-listen".into())
                        .small()
                        .icon(lucide("headphones"))
                        .map(|b| if self.listening { b.danger() } else { b.secondary() })
                        .label(if self.listening { tr("Dejar de escuchar", "Stop listening") } else { tr("Escucharme", "Listen") })
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_listen(window, cx))),
                )
            }))
            .when(self.listening, |el| {
                el.child(div().text_xs().text_color(palette::warn()).child(tr(
                    "Usa auriculares: con altavoces, el micro se oiría a sí mismo. Sólo lo oyes tú, con un ligero retraso.",
                    "Use headphones: with speakers, the mic would pick itself up. Only you hear it, slightly delayed.",
                )))
            })
            .child(
                v_flex()
                    .max_h(px(440.))
                    .gap_2()
                    .when(self.filters.is_empty(), |el| el.child(div().py_4().text_sm().text_color(muted).child(empty)))
                    .children(self.filters.iter().enumerate().map(|(ix, slot)| self.filter_card(ix, slot, cx)))
                    .overflow_y_scrollbar(),
            )
            .child(div().text_xs().text_color(muted).child(tr(
                "Se aplican de arriba abajo, antes del volumen. Un filtro apagado no gasta CPU.",
                "Applied from top to bottom, before the volume. A filter that's off uses no CPU.",
            )))
    }
}

// ---------- Añadir una entrada ----------

/// Aplicaciones abiertas, sin repetir y en orden. Bloquea: fuera del hilo de la interfaz.
pub fn open_apps() -> Vec<String> {
    let mut apps: Vec<String> = devices::list_shareable().windows.into_iter().map(|w| w.app).collect();
    apps.sort_by_key(|app| app.to_lowercase());
    apps.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    apps
}

struct SourcePicker {
    main: WeakEntity<MainView>,
    /// `None` mientras se buscan.
    apps: Option<Vec<String>>,
    _task: Task<()>,
}

pub fn open_picker(_: &mut MainView, window: &mut Window, cx: &mut Context<MainView>) {
    let main = cx.entity().downgrade();
    let picker = cx.new(|cx| {
        let load = cx.background_spawn(async { open_apps() });
        let task = cx.spawn(async move |this: WeakEntity<SourcePicker>, cx| {
            let apps = load.await;
            this.update(cx, |this, cx| {
                this.apps = Some(apps);
                cx.notify();
            })
            .ok();
        });
        SourcePicker { main, apps: None, _task: task }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(tr("Añadir audio", "Add audio")).w(px(460.)).child(picker.clone())
    });
}

impl Render for SourcePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let mics = self.main.upgrade().map(|m| m.read(cx).mics.clone()).unwrap_or_default();
        let title = |text: &'static str| div().pt_2().px_1().text_xs().font_semibold().text_color(muted).child(text);
        let item = |id: ElementId, icon: &'static str, name: String, kind: ExtraAudioKind| {
            let main = self.main.clone();
            h_flex()
                .id(id)
                .h(px(32.))
                .px_2()
                .gap_2()
                .rounded(theme.radius)
                .text_sm()
                .cursor_pointer()
                .hover(|s| s.bg(palette::row_hover()))
                .child(lucide(icon).small())
                .child(div().min_w_0().truncate().child(name.clone()))
                .on_click(move |_, window, cx| {
                    main.update(cx, |m, cx| m.add_extra_audio(name.clone(), kind.clone(), cx)).ok();
                    window.close_dialog(cx);
                })
        };
        let apps = self.apps.iter().flatten().enumerate().map(|(ix, app)| {
            item(("app-audio", ix).into(), "volume-2", app.clone(), ExtraAudioKind::App { process: app.clone() })
        });
        let devices = mics.iter().enumerate().map(|(ix, mic)| {
            item(("mic-audio", ix).into(), "mic", mic.name.clone(), ExtraAudioKind::Device { device: mic.id.clone() })
        });
        v_flex()
            .gap_2()
            .child(
                v_flex()
                    .max_h(px(420.))
                    .child(title(tr("Aplicaciones abiertas", "Open apps")))
                    .when(self.apps.is_none(), |el| el.child(div().px_2().text_sm().text_color(muted).child(tr("Buscando…", "Searching…"))))
                    .children(apps)
                    .child(title(tr("Micrófonos y entradas", "Microphones and inputs")))
                    .children(devices)
                    .overflow_y_scrollbar(),
            )
            .child(div().text_xs().text_color(muted).child(tr(
                "Una aplicación también suena en «Audio del sistema»: silencia ese canal si quieres controlarlas por separado.",
                "An app also plays in “System audio”: mute that channel if you want to control them separately.",
            )))
    }
}
