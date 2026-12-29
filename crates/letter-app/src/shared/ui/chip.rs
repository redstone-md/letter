use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use super::{
    button::ClickHandler,
    icon::{IconName, icon},
    measure::{TypeScale, dp, inner_ring},
};
use crate::shared::{palette::Palette, plural::grouped};

/// A filter above a list, with the number of mails it leaves.
#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    count: Option<u64>,
    is_selected: bool,
    is_outlined: bool,
    on_click: ClickHandler,
}

impl Chip {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        is_selected: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            count: None,
            is_selected,
            is_outlined: false,
            on_click: Box::new(on_click),
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Where nothing around it shows that it can be pressed.
    pub fn outlined(mut self) -> Self {
        self.is_outlined = true;
        self
    }

    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let color = if self.is_selected {
            palette.text
        } else {
            palette.muted
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .aria_selected(self.is_selected)
            .h(dp(28.))
            .px(dp(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(7.))
            .rounded(px(7.))
            .type_body()
            .whitespace_nowrap()
            .text_color(color)
            .map(|this| {
                if self.is_selected {
                    this.bg(palette.selected).font_weight(FontWeight::MEDIUM)
                } else {
                    this.hover(|style| style.bg(palette.hover))
                }
            })
            .when(self.is_outlined, |this| {
                this.border_1().border_color(palette.border_strong)
            })
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(self.on_click)
            .children(self.icon.map(|name| icon(name, dp(16.), color)))
            .child(self.label)
            .children(
                self.count
                    .map(|count| div().text_color(palette.muted).child(grouped(count))),
            )
    }
}
