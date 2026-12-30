//! What the sheets have in common.

use gpui::{App, Div, Entity, SharedString, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, TypeScale, dp},
    },
};

/// The question, and at the other end what it is about.
pub fn head(title: String, about: Option<impl Into<SharedString>>, cx: &App) -> Div {
    div()
        .px(dp(24.))
        .pt(dp(20.))
        .pb(dp(8.))
        .flex()
        .items_center()
        .gap(dp(24.))
        .child(div().flex_none().type_heading().child(title))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .text_color(Palette::of(cx).muted)
                .children(about.map(Into::into)),
        )
}

/// `others` on the left, "Cancel" and the main button on the right.
pub fn foot(
    session: &Entity<Session>,
    others: impl IntoIterator<Item = Button>,
    main: Button,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let session = session.clone();
    div()
        .px(dp(24.))
        .py(dp(14.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(dp(8.))
        .border_t_1()
        .border_color(palette.border)
        .rounded_b(px(12.))
        .bg(palette.raised)
        .children(others)
        .child(div().flex_1())
        .child(
            Button::new("cancel", t!("action.cancel"))
                .key("Esc")
                .on_click(move |_, _, cx| session.update(cx, Session::end_question)),
        )
        .child(main)
}

/// Why it does not go on yet.
pub fn fault(text: String, cx: &App) -> Div {
    div()
        .px(dp(12.))
        .pt(dp(8.))
        .text_color(Palette::of(cx).signal)
        .child(text)
}
