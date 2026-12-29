//! A word that leads somewhere, inside a line of text.

use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::shared::{
    palette::Palette,
    ui::{IconName, TypeScale, dp, icon, inner_ring},
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Blue is what can be acted on. The keys that do the same stand beside it.
#[derive(IntoElement)]
pub struct TextLink {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    keys: Option<SharedString>,
    is_on_desk: bool,
    on_click: ClickHandler,
}

impl TextLink {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            keys: None,
            is_on_desk: false,
            on_click: Box::new(on_click),
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// Beside the sheet, where blue is hard to read.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }
}

impl RenderOnce for TextLink {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (text, over, pressed) = if self.is_on_desk {
            (
                palette.desk_focus,
                palette.desk_hover,
                palette.desk_selected,
            )
        } else {
            (palette.accent, palette.hover, palette.selected)
        };
        let keys = self.keys.map(|keys| {
            div()
                .type_note()
                .font_weight(FontWeight::NORMAL)
                .text_color(palette.muted)
                .child(keys)
        });
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .h(dp(28.))
            .px(dp(6.))
            .mx(dp(-6.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(6.))
            .rounded(px(7.))
            .type_body()
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(text)
            .hover(|style| style.bg(over))
            .active(|style| style.bg(pressed))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(text)))
            .on_click(self.on_click)
            .children(self.icon.map(|symbol| icon(symbol, dp(16.), text)))
            .child(self.label)
            .children(keys)
    }
}
