use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use super::icon::{IconName, icon};
use crate::shared::{assets::FONT_FAMILY, palette::Palette};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A button with a label. Neutral unless marked as the primary action.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    primary: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            primary: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (background, text) = if self.primary {
            (palette.accent, palette.on_accent)
        } else {
            (palette.raised, palette.text)
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .h(px(32.))
            .px_3()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .rounded(px(7.))
            .bg(background)
            .text_color(text)
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .when(!self.primary, |this| {
                this.border_1().border_color(palette.border)
            })
            .children(self.icon.map(|name| icon(name, px(15.), text)))
            .child(self.label)
            .map(|this| match self.on_click {
                Some(handler) if !self.disabled => this
                    .tab_index(0)
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.86))
                    .focus_visible(|style| style.border_2().border_color(palette.text))
                    .on_click(handler),
                _ => this.opacity(0.5),
            })
    }
}

/// A square button with an icon. The label serves tooltips and screen readers.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    active: bool,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            active: false,
            on_click: None,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let color = if self.active {
            palette.accent
        } else {
            palette.muted
        };
        let label = self.label.clone();
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label)
            .size(px(34.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .tab_index(0)
            .when(self.active, |this| this.bg(palette.selected))
            .hover(|style| style.bg(palette.hover))
            .focus_visible(|style| style.border_2().border_color(palette.accent))
            .tooltip(move |_, cx| cx.new(|_| Tooltip(label.clone())).into())
            .child(icon(self.icon, px(18.), color))
            .when_some(self.on_click, |this, handler| this.on_click(handler))
    }
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .px_2()
            .py_1()
            .rounded(px(5.))
            .bg(palette.text)
            .text_color(palette.surface)
            .font_family(FONT_FAMILY)
            .text_size(px(12.))
            .child(self.0.clone())
    }
}
