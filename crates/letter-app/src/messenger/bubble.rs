use gpui::{App, Div, Entity, FontWeight, div, prelude::*, px};
use letter_mail::{Message, ReplyText};

use crate::{
    mail::received_files,
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{TypeScale, dp, linked_text},
    },
};

/// One message of a chat.
pub(super) fn bubble(
    index: usize,
    message: &Message,
    shows_subject: bool,
    session: &Entity<Session>,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let background = if message.outgoing {
        palette.own_bubble
    } else {
        palette.bubble
    };
    let (from, source) = (session.clone(), message.clone());
    let open = move |index: usize, _: &str, cx: &mut App| {
        from.update(cx, |session, cx| {
            session.open_attachment(&source, index, cx)
        });
    };
    div()
        .max_w(gpui::relative(0.76))
        .px(dp(12.))
        .py(dp(8.))
        .flex()
        .flex_col()
        .gap(dp(4.))
        .type_body()
        .rounded(px(10.))
        // The square corner points at whoever wrote the message.
        .map(|this| {
            if message.outgoing {
                this.rounded_br(px(3.))
            } else {
                this.rounded_bl(px(3.))
            }
        })
        .bg(background)
        .when(shows_subject, |this| {
            this.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.ink)
                    .child(message.subject.clone()),
            )
        })
        .when(!message.body.trim().is_empty(), |this| {
            let text = ReplyText::split(&message.body).fresh;
            this.child(linked_text(("bubble", index), text, cx))
        })
        .children(received_files(message, session, open, cx))
        .child(
            div()
                .flex()
                .justify_end()
                .type_note()
                .text_color(palette.muted)
                .child(DateLabel::new(message.sent_at).time()),
        )
}
