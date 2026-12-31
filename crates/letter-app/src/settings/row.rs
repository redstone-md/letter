use gpui::{App, Context, Div, Entity, IntoElement, SharedString, div, prelude::*};

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Toggle, TypeScale, dp},
    },
};

/// A setting: what it does on the left, its control on the right.
pub fn row(
    title: impl Into<SharedString>,
    hint: Option<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    div()
        .min_h(dp(52.))
        .py(dp(8.))
        .flex()
        .items_center()
        .gap(dp(16.))
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(title.into())
                .children(hint.map(|hint| div().type_note().text_color(palette.muted).child(hint))),
        )
        .child(control)
}

/// A setting that is on or off.
pub fn switch(
    session: &Entity<Session>,
    id: &'static str,
    title: String,
    hint: String,
    on: bool,
    change: fn(&mut Session, bool, &mut Context<Session>),
    cx: &App,
) -> Div {
    let session = session.clone();
    let toggle = Toggle::new(id, title.clone(), on, move |on, _, cx| {
        session.update(cx, |session, cx| change(session, on, cx));
    });
    row(title, Some(hint.into()), toggle, cx)
}
