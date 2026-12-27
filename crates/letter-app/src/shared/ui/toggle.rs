use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use crate::shared::palette::Palette;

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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (on, on_change) = (self.on, self.on_change);
        div()
            .id(self.id)
            .role(gpui::Role::Switch)
            .aria_label(self.label)
            .aria_toggled(on.into())
            .w(px(38.))
            .h(px(22.))
            .p(px(3.))
            .flex()
            .flex_none()
            .when(on, |this| this.justify_end())
            .rounded_full()
            .cursor_pointer()
            .tab_index(0)
            .bg(if on { palette.accent } else { palette.border })
            .focus_visible(|style| style.border_2().border_color(palette.text))
            .on_click(move |_, window, cx| on_change(!on, window, cx))
            .child(div().size(px(16.)).rounded_full().bg(if on {
                palette.on_accent
            } else {
                palette.surface
            }))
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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .flex()
            .flex_none()
            .p(px(3.))
            .gap(px(2.))
            .rounded(px(8.))
            .bg(palette.canvas)
            .children(self.options.into_iter().enumerate().map(|(index, label)| {
                let on_change = self.on_change.clone();
                let selected = index == self.selected;
                div()
                    .id((self.id.clone(), index))
                    .role(gpui::Role::RadioButton)
                    .aria_label(label.clone())
                    .aria_selected(selected)
                    .h(px(26.))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .tab_index(0)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if selected {
                        palette.text
                    } else {
                        palette.muted
                    })
                    .when(selected, |this| this.bg(palette.surface))
                    .focus_visible(|style| style.border_2().border_color(palette.accent))
                    .on_click(move |_, window, cx| on_change(index, window, cx))
                    .child(label)
            }))
    }
}
