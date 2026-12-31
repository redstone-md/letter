//! A field of a form with a single purpose: higher than those of a toolbar,
//! with room for a symbol before and a button behind.

use gpui::{AnyElement, App, Div, Entity, Focusable, Window, div, prelude::*, px};

use super::{
    TextField, dp,
    icon::{IconName, icon},
    inner_ring,
};
use crate::shared::palette::Palette;

pub fn tall_field(
    field: &Entity<TextField>,
    symbol: Option<IconName>,
    behind: Option<AnyElement>,
    window: &Window,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let is_here = field.focus_handle(cx).is_focused(window);
    let edge = if is_here { palette.accent } else { palette.bar };
    div()
        .h(dp(40.))
        .pl(dp(12.))
        .pr(dp(if behind.is_some() { 6. } else { 12. }))
        .flex()
        .items_center()
        .gap(dp(8.))
        .rounded(px(7.))
        .border_1()
        .border_color(edge)
        .when(is_here, |this| this.shadow(inner_ring(edge)))
        .bg(palette.surface)
        .children(symbol.map(|name| icon(name, dp(16.), palette.muted)))
        .child(div().flex_1().min_w_0().child(field.clone()))
        .children(behind)
}
