use std::sync::Arc;

use gpui::{
    App, ClickEvent, ElementId, FocusHandle, FontWeight, IntoElement, RenderOnce, SharedString,
    Window, div, prelude::*, px,
};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp, focus_ring},
    working::Working,
};
use crate::shared::palette::{Palette, mix};

pub(super) type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A button with a label. Neutral unless marked as the primary action.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    name: Option<SharedString>,
    icon: Option<IconName>,
    key: Option<SharedString>,
    is_primary: bool,
    is_final: bool,
    height: f32,
    is_on_desk: bool,
    is_quiet: bool,
    is_disabled: bool,
    is_busy: bool,
    focus: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            name: None,
            icon: None,
            key: None,
            is_primary: false,
            is_final: false,
            height: 32.,
            is_on_desk: false,
            is_quiet: false,
            is_disabled: false,
            is_busy: false,
            focus: None,
            on_click: None,
        }
    }

    /// What a screen reader says instead of a label that is short for the eye.
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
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

    /// For what nobody can bring back afterwards.
    pub fn final_act(mut self) -> Self {
        self.is_final = true;
        self
    }

    /// For rows and lines of text.
    pub fn small(mut self) -> Self {
        self.height = 28.;
        self
    }

    /// For the one decision of a page.
    pub fn large(mut self) -> Self {
        self.height = 40.;
        self
    }

    /// Beside the sheet instead of on it.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }

    /// For a toolbar, where frames around every action would be noise.
    pub fn quiet(mut self) -> Self {
        self.is_quiet = true;
        self
    }

    /// Lets its view put the keyboard on it.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    /// Its work goes on: it takes no second press, and the label says what is
    /// done.
    pub fn busy(mut self, busy: bool) -> Self {
        self.is_busy = busy;
        self.is_disabled |= busy;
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
        let mark = self.is_busy.then(|| {
            let id = ElementId::NamedChild(Arc::new(self.id.clone()), "busy".into());
            let mark = Working::new(id, self.label.clone());
            mark.silent_words().patient().of_a_server()
        });
        let is_dead = self.is_disabled || self.on_click.is_none();
        let (fill, text, note) = if is_dead && !self.is_on_desk {
            // Half of a colour has no contrast that could be relied on.
            (palette.raised, palette.muted, palette.muted)
        } else if self.is_final {
            (palette.signal, palette.surface, palette.surface)
        } else if self.is_primary {
            (palette.accent, palette.on_accent, palette.on_accent)
        } else if self.is_on_desk {
            let clear = gpui::transparent_black();
            (clear, palette.desk_text, palette.desk_muted)
        } else if self.is_quiet {
            (gpui::transparent_black(), palette.text, palette.muted)
        } else {
            (palette.surface, palette.text, palette.muted)
        };
        let (over, pressed) = if self.is_final {
            let over = mix(palette.signal, palette.text, 0.18);
            (over, over)
        } else if self.is_primary {
            (palette.accent_hover, palette.accent_hover)
        } else if self.is_on_desk {
            (palette.desk_hover, palette.desk_selected)
        } else {
            (palette.hover, palette.selected)
        };
        let padding = match self.height {
            ..30. => 10.,
            ..36. => 12.,
            _ => 18.,
        };
        let (ring, ground) = if self.is_on_desk {
            (palette.desk_focus, palette.desk)
        } else {
            (palette.accent, palette.surface)
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.name.unwrap_or_else(|| self.label.clone()))
            .h(dp(self.height))
            .px(dp(padding))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .border_1()
            .border_color(match (self.is_primary, self.is_quiet) {
                _ if self.is_final && !is_dead => palette.signal,
                (true, _) if !is_dead => palette.accent,
                (_, false) if self.is_on_desk => palette.desk_muted,
                (_, true) => gpui::transparent_black(),
                _ => palette.border_strong,
            })
            .bg(fill)
            .text_color(text)
            .type_body()
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .children(mark)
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
                    .focus_visible(|style| style.shadow(focus_ring(ring, ground)))
                    .when_some(self.focus, |this, focus| this.track_focus(&focus))
                    .on_click(handler),
                _ if self.is_on_desk => this.opacity(0.5),
                _ => this,
            })
    }
}
