use std::time::Duration;

use gpui::{
    AnimationExt, App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString,
    Window, div, prelude::*, px,
};

use super::{
    hover::{Hover, fill},
    icon::{IconName, icon, scaled},
};
use crate::shared::{
    assets::FONT_FAMILY,
    motion::{enter, lively},
    palette::Palette,
};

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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (background, text) = if self.primary {
            (palette.accent, palette.on_accent)
        } else {
            (palette.raised, palette.text)
        };
        let hover = Hover::new(&self.id, window, cx);
        let is_enabled = self.on_click.is_some() && !self.disabled;
        hover
            .track(div().id(self.id))
            .relative()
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
            .when(is_enabled, |this| {
                this.child(hover.fill(text.opacity(if self.primary { 0.14 } else { 0.07 }), px(7.)))
            })
            .children(self.icon.map(|name| icon(name, px(15.), text)))
            .child(div().relative().child(self.label))
            .map(|this| match self.on_click {
                Some(handler) if !self.disabled => this
                    .tab_index(0)
                    .cursor_pointer()
                    .active(|style| style.opacity(0.75))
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
    small: bool,
    on_sidebar: bool,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            active: false,
            small: false,
            on_sidebar: false,
            on_click: None,
        }
    }

    /// Uses the colours of the sidebar.
    pub fn on_sidebar(mut self) -> Self {
        self.on_sidebar = true;
        self
    }

    /// For rows, where the usual size does not fit.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let hover = Hover::new(&self.id, window, cx);
        let (color, active_fill, hover_fill) = match (self.on_sidebar, self.active) {
            (false, true) => (palette.accent, palette.selected, palette.hover),
            (false, false) => (palette.muted, palette.selected, palette.hover),
            (true, active) => (
                if active {
                    palette.sidebar_text
                } else {
                    palette.sidebar_muted
                },
                palette.sidebar_selected,
                palette.sidebar_text.opacity(0.08),
            ),
        };
        let label = self.label.clone();
        // The icon leans towards the pointer and pops when it is switched on.
        let scale = 1.
            + f32::from(u8::from(hover.is_over())) * 0.1
            + f32::from(u8::from(self.active)) * 0.08;
        hover
            .track(div().id(self.id))
            .relative()
            .role(gpui::Role::Button)
            .aria_label(self.label)
            .size(px(if self.small { 28. } else { 36. }))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .tab_index(0)
            .active(|style| style.opacity(0.6))
            .focus_visible(|style| style.border_2().border_color(palette.accent))
            .tooltip(move |_, cx| cx.new(|_| Tooltip(label.clone())).into())
            .child(fill("active-fill", self.active, active_fill, px(7.)))
            .child(hover.fill(hover_fill, px(7.)))
            .child(
                icon(self.icon, px(if self.small { 15. } else { 18. }), color).with_spring(
                    "scale",
                    lively(scale),
                    scaled,
                ),
            )
            .when_some(self.on_click, |this, handler| this.on_click(handler))
    }
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let bubble = div()
            .px_2()
            .py_1()
            .rounded(px(5.))
            .bg(palette.text)
            .text_color(palette.surface)
            .font_family(FONT_FAMILY)
            .text_size(px(12.))
            .child(self.0.clone());
        enter(bubble, "tooltip", Duration::ZERO, 4.)
    }
}
