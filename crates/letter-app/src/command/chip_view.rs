use gpui::{App, ClickEvent, ElementId, Stateful, Window, div, prelude::*, px};
use rust_i18n::t;

use crate::shared::{
    palette::Palette,
    ui::{IconName, dp, icon, inner_ring},
};

/// A limit of a search, which one press takes out.
pub fn removable_chip(
    id: impl Into<ElementId>,
    label: String,
    remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<gpui::Div> {
    let palette = Palette::of(cx);
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(t!("command.remove", chip = label).into_owned())
        .h(dp(28.))
        .max_w_full()
        .px(dp(10.))
        .flex()
        .items_center()
        .gap(dp(7.))
        .rounded(px(7.))
        .bg(palette.selected)
        .hover(|style| style.bg(palette.hover))
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
        .on_click(remove)
        .child(div().min_w_0().truncate().child(label))
        .child(icon(IconName::Close, dp(12.), palette.muted))
}
