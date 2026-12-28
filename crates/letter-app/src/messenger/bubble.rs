use chrono::Utc;
use gpui::{App, Div, Entity, FontWeight, div, prelude::*, px};
use letter_attention::ReturnItem;
use letter_mail::{Message, ReplyText};

use crate::{
    attention::Decision,
    mail::received_files,
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Pennant, TypeScale, dp, linked_text},
    },
};

/// The open case that the message belongs to, with the time that is left.
fn case_line(message: &Message, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let state = session.read(cx);
    let case = state.attention.case_of(&message.key)?;
    let latest = state
        .open_messages()
        .iter()
        .rfind(|it| case.keys.contains(&it.key));
    // Several mails of a case show it once.
    if latest.map(|it| it.id) != Some(message.id) {
        return None;
    }
    let due = case.time_left(Utc::now());
    let done = Decision::Done.icon_button(session, &ReturnItem::Case(case.id));
    let line = div().flex().items_center().justify_between().gap(dp(12.));
    let time = Pennant::new(due.urgency(), due.words(), 26.);
    Some(line.child(time).child(done))
}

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
        .children(case_line(message, session, cx))
        .child(
            div()
                .flex()
                .justify_end()
                .type_note()
                .text_color(palette.muted)
                .child(DateLabel::new(message.sent_at).time()),
        )
}
