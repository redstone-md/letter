use gpui::{
    AnyView, App, ClickEvent, ElementId, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use super::{
    button::ClickHandler,
    icon::{IconName, icon},
    measure::{dp, inner_ring},
    tooltip::{TOOLTIP_DELAY, Tooltip},
    working::Working,
};
use crate::shared::palette::Palette;

/// A button with only an icon. The label serves tooltips and screen readers.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    key: Option<SharedString>,
    is_active: bool,
    is_outlined: bool,
    is_on_desk: bool,
    is_disabled: bool,
    is_working: bool,
    on_click: Option<ClickHandler>,
    tooltip: OwnTooltip,
}

type BuildTooltip = Box<dyn Fn(&mut Window, &mut App) -> AnyView>;

enum OwnTooltip {
    Label,
    Other(BuildTooltip),
    None,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            key: None,
            is_active: false,
            is_outlined: false,
            is_on_desk: false,
            is_disabled: false,
            is_working: false,
            on_click: None,
            tooltip: OwnTooltip::Label,
        }
    }

    /// The key that does the same, shown in the tooltip.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Uses the colours of the desk.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }

    /// For buttons that appear over a row.
    pub fn outlined(mut self) -> Self {
        self.is_outlined = true;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.is_active = active;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.is_disabled = disabled;
        self
    }

    /// What it asked for goes on. It can be asked for again meanwhile.
    pub fn working(mut self, is_working: bool) -> Self {
        self.is_working = is_working;
        self
    }

    /// In place of the label; `None` while something lies there that says more.
    pub fn tooltip(
        mut self,
        tooltip: Option<impl Fn(&mut Window, &mut App) -> AnyView + 'static>,
    ) -> Self {
        self.tooltip = tooltip.map_or(OwnTooltip::None, |it| OwnTooltip::Other(Box::new(it)));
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
        let (color, active_fill, over, ring) = if self.is_on_desk {
            let color = if self.is_active {
                palette.desk_text
            } else {
                palette.desk_muted
            };
            (
                color,
                palette.desk_selected,
                palette.desk_hover,
                palette.desk_focus,
            )
        } else {
            let color = if self.is_active {
                palette.accent
            } else if self.is_outlined {
                palette.text
            } else {
                palette.muted
            };
            let over = if self.is_outlined {
                palette.selected
            } else {
                palette.hover
            };
            (color, palette.selected, over, palette.accent)
        };
        let symbol = if self.is_working {
            let mark = Working::new("button-working", self.label.clone()).silent_words();
            let mark = if self.is_on_desk {
                mark.on_desk()
            } else {
                mark
            };
            mark.into_any_element()
        } else {
            icon(self.icon, dp(16.), color).into_any_element()
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .w(dp(30.))
            .h(dp(28.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .when(self.is_outlined, |this| {
                this.border_1()
                    .border_color(palette.border_strong)
                    .bg(palette.surface)
            })
            .when(self.is_active, |this| this.bg(active_fill))
            .map(|this| {
                if self.is_disabled {
                    return this.opacity(0.45);
                }
                this.hover(|style| style.bg(over))
                    .active(|style| style.bg(active_fill))
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(inner_ring(ring)))
            })
            .tooltip_show_delay(TOOLTIP_DELAY)
            .map(|this| match self.tooltip {
                OwnTooltip::Label => this.tooltip(Tooltip::of(self.label, self.key)),
                OwnTooltip::Other(tooltip) => this.tooltip(tooltip),
                OwnTooltip::None => this,
            })
            .child(symbol)
            .when_some(
                self.on_click.filter(|_| !self.is_disabled),
                |this, handler| this.on_click(handler),
            )
    }
}
