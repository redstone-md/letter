//! The line above the groups.

use gpui::{App, Div, div, prelude::*};
use rust_i18n::t;

use super::{
    row::{HEAD, Widths, cell},
    state::Tab,
};
use crate::shared::{
    palette::Palette,
    ui::{TypeScale, dp},
};

/// The names of the columns, in the widths of the rows below them.
pub fn columns(tab: Tab, is_cramped: bool, cx: &App) -> Div {
    let widths = Widths::of(is_cramped);
    let name = |key: &str| t!(key).into_owned();
    let title = |key: &str| div().flex_1().min_w_0().child(name(key));
    let row = div()
        .h(dp(HEAD))
        .px(dp(12.))
        .flex()
        .flex_none()
        .items_center()
        .border_b_1()
        .border_color(Palette::of(cx).border)
        .type_note()
        .text_color(Palette::of(cx).muted)
        .child(cell(widths.mark));
    let row = match tab {
        Tab::Notices => row
            .child(cell(widths.who).child(name("groups.column.who")))
            .child(title("groups.column.about"))
            .child(cell(widths.state).child(name("groups.column.state")))
            .child(cell(widths.count).child(name("groups.column.week")))
            .children(
                widths
                    .bars
                    .map(|width| cell(width).child(name("groups.column.days"))),
            ),
        Tab::Newsletters => row
            .child(title("groups.column.newsletter"))
            .child(cell(widths.often).child(name("groups.column.often")))
            .child(cell(widths.opened).child(name("groups.column.read"))),
    };
    row.child(cell(widths.decision).child(name("groups.column.decision")))
}
