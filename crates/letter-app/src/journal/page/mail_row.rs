//! A mail below its entry.

use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*, px};
use rust_i18n::t;

use super::row::frame;
use crate::{
    journal::entry::Row,
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, TypeScale, dp, inner_ring},
    },
};

pub(super) fn mail(session: &Entity<Session>, index: usize, row: &Row, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let subject = if row.subject.trim().is_empty() {
        t!("mail.no_subject").into_owned()
    } else {
        row.subject.clone()
    };
    let label = SharedString::from(format!("{}, {subject}, {}", row.who, row.note));
    let id = row.mail;
    let opening = session.clone();
    let undo = row.decision.map(|decision| {
        let session = session.clone();
        Button::new(("undo-one", index), t!("act.undo"))
            .small()
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let words = t!("bar.undone.decision").into_owned();
                session.update(cx, |session, cx| {
                    session.undo_decisions(vec![decision], words, cx);
                });
            })
    });
    let date = id.and_then(|id| id.listed_at());
    let date = date.map(|at| DateLabel::new(at).short());
    frame(("inside", index), cx)
        .pl(dp(116.))
        .aria_label(label)
        .when_some(id, |this, id| {
            this.role(gpui::Role::Button)
                .hover(|style| style.bg(palette.hover))
                .tab_index(0)
                .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                .on_click(move |_, _, cx| {
                    opening.update(cx, |session, cx| session.open_message(id, cx));
                })
        })
        .child(
            div()
                .w(dp(170.))
                .flex_none()
                .truncate()
                .child(row.who.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(palette.muted)
                .child(subject),
        )
        .child(
            div()
                .flex_none()
                .max_w(dp(320.))
                .truncate()
                .type_note()
                .text_color(if row.is_trouble {
                    palette.signal
                } else {
                    palette.muted
                })
                .child(row.note.clone()),
        )
        .child(
            div()
                .flex_none()
                .min_w(px(0.))
                .type_note()
                .text_color(palette.muted)
                .children(date),
        )
        .children(undo)
        .into_any_element()
}
