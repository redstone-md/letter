use std::rc::Rc;

use gpui::{
    AnimationExt, App, Bounds, ClickEvent, ElementId, FontWeight, IntoElement, KeyboardButton,
    Pixels, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp, focus_ring, inner_ring},
};
use crate::shared::{motion::quick, palette::Palette};

type ChangeHandler<T> = Box<dyn Fn(T, &mut Window, &mut App) + 'static>;
type SharedChangeHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App) + 'static>;

/// An on/off switch.
#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    label: SharedString,
    on: bool,
    on_change: ChangeHandler<bool>,
}

impl Toggle {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on: bool,
        on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on,
            on_change: Box::new(on_change),
        }
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (on, on_change) = (self.on, self.on_change);
        div()
            .id(self.id)
            .role(gpui::Role::Switch)
            .aria_label(self.label)
            .aria_toggled(on.into())
            .w(px(36.))
            .h(px(20.))
            .relative()
            .flex_none()
            .rounded_full()
            .tab_index(0)
            // Off is an empty outline, so it cannot be taken for on in the dark.
            .border_1()
            .border_color(if on { palette.accent } else { palette.muted })
            .when(on, |this| this.bg(palette.accent))
            .focus_visible(|style| style.shadow(focus_ring(palette.accent, palette.surface)))
            .on_click(move |_, window, cx| on_change(!on, window, cx))
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(if on { palette.on_accent } else { palette.muted })
                    .with_spring("knob", quick(on, window), |knob, phase| {
                        knob.left(phase.interpolate(px(3.), px(19.)))
                    }),
            )
    }
}

/// A choice between a few options shown side by side.
#[derive(IntoElement)]
pub struct Segmented {
    id: SharedString,
    options: Vec<SharedString>,
    selected: usize,
    on_change: SharedChangeHandler<usize>,
}

impl Segmented {
    pub fn new(
        id: impl Into<SharedString>,
        options: Vec<SharedString>,
        selected: usize,
        on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            options,
            selected,
            on_change: Rc::new(on_change),
        }
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // Labels differ in width, so the thumb needs their measured places.
        let measured =
            window.use_keyed_state(self.id.clone(), cx, |_, _| Vec::<Bounds<Pixels>>::new());
        let place = match measured.read(cx).as_slice() {
            [first, ..] => measured
                .read(cx)
                .get(self.selected)
                .map(|bounds| (bounds.left() - first.left(), bounds.size.width)),
            [] => None,
        };
        let options = div()
            .relative()
            .flex()
            .gap(px(2.))
            .on_children_prepainted(move |bounds, window, cx| {
                if *measured.read(cx) != bounds {
                    // A change while a frame is drawn does not ask for another
                    // one, and labels change with the language.
                    let measured = measured.clone();
                    window.on_next_frame(move |_, cx| {
                        measured.update(cx, |measured, cx| {
                            *measured = bounds;
                            cx.notify();
                        });
                    });
                }
            })
            .children(self.options.into_iter().enumerate().map(|(index, label)| {
                let on_change = self.on_change.clone();
                let selected = index == self.selected;
                div()
                    .id((self.id.clone(), index))
                    .role(gpui::Role::RadioButton)
                    .aria_label(label.clone())
                    .aria_selected(selected)
                    .h(dp(26.))
                    .px(dp(12.))
                    .flex()
                    .items_center()
                    .rounded(px(5.))
                    .tab_index(0)
                    .type_body()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if selected {
                        palette.text
                    } else {
                        palette.muted
                    })
                    .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                    .on_click(move |_, window, cx| on_change(index, window, cx))
                    .child(label)
            }));
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .p(px(3.))
            .rounded(px(7.))
            .bg(palette.raised)
            .border_1()
            .border_color(palette.border)
            .children(place.map(|(left, width)| {
                div()
                    .absolute()
                    .top(px(3.))
                    .h(dp(26.))
                    .rounded(px(5.))
                    .bg(palette.selected)
                    .with_spring("left", quick(left + px(3.), window), |thumb, left| {
                        thumb.left(left)
                    })
                    .map_element(move |thumb| thumb.w(width))
            }))
            .child(options)
    }
}

/// Whether one thing of a list takes part.
#[derive(IntoElement)]
pub struct Tick {
    id: ElementId,
    label: SharedString,
    on: bool,
    is_of_row: bool,
    on_change: SharedChangeHandler<bool>,
}

impl Tick {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on: bool,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on,
            is_of_row: false,
            on_change: Rc::new(move |on, window, cx| on_change(&on, window, cx)),
        }
    }

    /// The keys of the sheet reach it through its row, so it takes no focus:
    /// after a click Enter goes on meaning the answer of the sheet.
    pub fn of_row(mut self) -> Self {
        self.is_of_row = true;
        self
    }
}

impl RenderOnce for Tick {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (on, on_change) = (self.on, self.on_change);
        div()
            .id(self.id)
            .role(gpui::Role::CheckBox)
            .aria_label(self.label)
            .aria_toggled(on.into())
            .size(dp(16.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(if on { palette.accent } else { palette.muted })
            .when(on, |this| {
                this.bg(palette.accent)
                    .child(icon(IconName::Check, dp(12.), palette.on_accent))
            })
            .when(!self.is_of_row, |this| {
                let ring = focus_ring(palette.accent, palette.surface);
                this.tab_index(0).focus_visible(|style| style.shadow(ring))
            })
            .on_click(move |event, window, cx| {
                // Enter means the answer of a form, so only Space changes it.
                let is_enter = matches!(
                    event,
                    ClickEvent::Keyboard(press) if press.button == KeyboardButton::Enter
                );
                if !is_enter {
                    on_change(!on, window, cx);
                }
            })
    }
}
