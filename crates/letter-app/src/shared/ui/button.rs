use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp, focus_ring},
};
use crate::shared::palette::Palette;

pub(super) type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A button with a label. Neutral unless marked as the primary action.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    key: Option<SharedString>,
    is_primary: bool,
    is_small: bool,
    is_quiet: bool,
    is_disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            key: None,
            is_primary: false,
            is_small: false,
            is_quiet: false,
            is_disabled: false,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The key that does the same, written behind the label.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn primary(mut self) -> Self {
        self.is_primary = true;
        self
    }

    /// For rows and lines of text.
    pub fn small(mut self) -> Self {
        self.is_small = true;
        self
    }

    /// For a toolbar, where frames around every action would be noise.
    pub fn quiet(mut self) -> Self {
        self.is_quiet = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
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
        let (fill, text, note) = if self.is_primary {
            (palette.accent, palette.on_accent, palette.on_accent)
        } else {
            (palette.surface, palette.text, palette.muted)
        };
        let (over, pressed) = if self.is_primary {
            (palette.accent_hover, palette.accent_hover)
        } else {
            (palette.hover, palette.selected)
        };
        let (height, padding) = if self.is_small {
            (28., 10.)
        } else {
            (32., 12.)
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .h(dp(height))
            .px(dp(padding))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .border_1()
            .border_color(match (self.is_primary, self.is_quiet) {
                (true, _) => palette.accent,
                (_, true) => gpui::transparent_black(),
                _ => palette.border_strong,
            })
            .bg(fill)
            .text_color(text)
            .type_body()
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .children(self.icon.map(|name| icon(name, dp(16.), text)))
            .child(self.label)
            .children(self.key.map(|key| {
                div()
                    .type_note()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(note)
                    .child(key)
            }))
            .map(|this| match self.on_click {
                Some(handler) if !self.is_disabled => this
                    .tab_index(0)
                    .hover(|style| style.bg(over))
                    .active(|style| style.bg(pressed))
                    .focus_visible(|style| {
                        style.shadow(focus_ring(palette.accent, palette.surface))
                    })
                    .on_click(handler),
                _ => this.opacity(0.5),
            })
    }
}
