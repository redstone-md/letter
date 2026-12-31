//! The button for rows that came while a page was open.

use gpui::{App, Div, Entity, div, prelude::*};

use crate::{
    session::Session,
    shared::{
        plural::plural,
        ui::{Button, dp},
    },
};

/// It stands in the head of the page, which keeps its height.
pub fn show_new(session: &Entity<Session>, cx: &App) -> Option<Div> {
    let count = session.read(cx).unshown();
    let session = session.clone();
    let show = Button::new("show-new", plural("now.new", count as u64))
        .small()
        .on_click(move |_, _, cx| session.update(cx, Session::lay_rows));
    (count > 0).then(|| {
        div()
            .flex_none()
            .h(dp(28.))
            .debug_selector(|| "show-new".into())
            .child(show)
    })
}
