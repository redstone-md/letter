//! Bubbles of letters that are not out: nobody may believe that they were sent.

use gpui::{App, Div, Entity, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::{
        Session,
        writing::{Leaving, Pending, plan_words},
    },
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, icon},
    },
};

pub(super) fn pending_bubble(
    index: usize,
    letter: &Pending,
    leaving: Leaving,
    session: &Entity<Session>,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let id = letter.id;
    let (sign, color, words) = match leaving {
        Leaving::Soon => (IconName::Clock, palette.muted, t!("chat.leaving")),
        Leaving::Planned(plan) => {
            let words = t!("outbox.goes_out", time = plan_words(plan));
            (IconName::Clock, palette.muted, words)
        }
        Leaving::Stuck => (IconName::Alert, palette.signal, t!("chat.not_sent")),
        Leaving::Unclear => (IconName::Alert, palette.signal, t!("chat.unclear")),
    };
    let from = session.clone();
    let open = Button::new(("open-pending", index), t!("chat.edit"))
        .small()
        .on_click(move |_, _, cx| from.update(cx, |session, cx| session.recall(id, cx)));
    let label = match leaving {
        Leaving::Soon | Leaving::Planned(_) => None,
        Leaving::Stuck => Some(t!("chat.retry")),
        Leaving::Unclear => Some(t!("outbox.send_again")),
    };
    let again = label.map(|label| {
        let from = session.clone();
        Button::new(("send-pending", index), label.into_owned())
            .small()
            .on_click(move |_, _, cx| from.update(cx, |session, cx| session.release(id, cx)))
    });
    div()
        .max_w(gpui::relative(0.76))
        .flex()
        .flex_col()
        .items_end()
        .gap(dp(4.))
        .type_body()
        .child(
            div()
                .px(dp(12.))
                .py(dp(8.))
                .rounded(px(10.))
                .rounded_br(px(3.))
                .border_1()
                .border_dashed()
                .border_color(color)
                .child(letter.text.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .type_note()
                .text_color(color)
                .child(icon(sign, dp(14.), color))
                .child(words.into_owned())
                .children(again)
                .child(open),
        )
}
