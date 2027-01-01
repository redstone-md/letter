use chrono::Utc;
use gpui::{App, Div, Entity, FontWeight, div, prelude::*, px};
use letter_attention::{MessageKey, ReturnItem};
use letter_mail::{Message, MessageId, ReplyText};

use crate::{
    attention::Decision,
    mail::received_files,
    restoring::{Restorations, lacks_in_bubble, lost_letters_line},
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{FilledIn, Pennant, TypeScale, dp, linked_text},
    },
    translation::{Translations, text_in, translation_line},
};

/// The open case that the message belongs to, with the time that is left.
fn case_line(message: &Message, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let state = session.read(cx);
    let case = state.attention.case_of(&message.key)?;
    if bearer(state.open_messages(), &case.keys) != Some(message.id) {
        return None;
    }
    let due = case.time_left(Utc::now());
    let done = Decision::Done.icon_button(session, &ReturnItem::Case(case.id));
    let line = div().flex().items_center().justify_between().gap(dp(12.));
    let time = Pennant::new(due.urgency(), due.words(), 26.);
    Some(line.child(time).child(done))
}

/// The one bubble of a case that shows its time: the last mail of the others,
/// because the user's own answer has no deadline.
fn bearer(messages: &[Message], case: &[MessageKey]) -> Option<MessageId> {
    let of_case = |it: &&Message| !it.outgoing && case.contains(&it.key);
    messages.iter().rfind(of_case).map(|it| it.id)
}

fn last_of_others(messages: &[Message]) -> Option<MessageId> {
    messages.iter().rfind(|it| !it.outgoing).map(|it| it.id)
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
    let state = session.read(cx);
    let translations = state.area::<Translations>();
    let in_place = |text: String| match translations {
        Some(all) if all.shown(message.id).is_some() => {
            (text_in(all, message.id, &text), FilledIn::default())
        }
        _ => {
            let restorations = state.area::<Restorations>();
            let mended = restorations.and_then(|all| all.mended(message.id, &text));
            mended.map_or_else(
                || (text, FilledIn::default()),
                |mended| (mended.text.clone(), FilledIn::of(&mended)),
            )
        }
    };
    // An offer below each bubble would be a wall of them.
    let is_begun = translations.is_some_and(|all| all.mails.contains_key(&message.id));
    let is_last = !message.outgoing && last_of_others(state.open_messages()) == Some(message.id);
    let translation = (is_begun || is_last).then(|| translation_line(message, session, cx));
    let translation = translation.flatten();
    let lacks_letters = lacks_in_bubble(message, state.area::<Restorations>());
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
                    .child(in_place(message.subject.clone()).0),
            )
        })
        .when(!message.body.trim().is_empty(), |this| {
            let text = ReplyText::split(&message.body).fresh;
            let (text, filled) = in_place(text);
            this.child(linked_text(("bubble", index), text, &filled, cx))
        })
        .children(received_files(message, session, open, cx))
        .children(lost_letters_line(message, lacks_letters, session, cx))
        .children(translation)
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

#[cfg(test)]
mod tests {
    use letter_settings::Settings;

    use super::*;
    use crate::app::services::Services;

    #[test]
    fn an_own_answer_carries_no_deadline() {
        let services = Services::demo(&Settings::default()).expect("sample mail");
        let chats = services.store.chats(None, 100).expect("the chats");
        let mut chats = chats.iter().map(|chat| {
            let messages = services.store.chat(&chat.account, &chat.key);
            messages.expect("a chat")
        });
        let is_mixed = |chat: &Vec<Message>| {
            chat.iter().any(|it| it.outgoing) && chat.iter().any(|it| !it.outgoing)
        };
        let mut chat = chats.find(is_mixed).expect("a chat with an answer");
        chat.sort_by_key(|message| message.outgoing);
        let keys: Vec<_> = chat.iter().map(|message| message.key.clone()).collect();
        let theirs = chat.iter().rfind(|message| !message.outgoing);
        assert_eq!(bearer(&chat, &keys), theirs.map(|it| it.id));
    }
}
