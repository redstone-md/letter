//! Sheets that ask one thing about a letter: when it goes out, which saved
//! reply, or whether to leave a newsletter.

mod choice_row;
mod host;
mod leaving;
mod parts;
mod reply_editor;
mod reply_picker;
mod send_time;

use chrono::Utc;
use gpui::Context;
use letter_language::Language;
use letter_mail::{Message, OutgoingId};
use letter_settings::SavedReply;

pub use host::Host;
pub use reply_picker::ReplyWanted;
pub use send_time::{Timing, WhenChosen};

use crate::session::{Session, writing::LeavingOffer};

#[derive(Clone)]
pub enum Question {
    /// When does this letter go out?
    SendTime(Timing),
    /// Which saved reply comes into the letter?
    Reply(ReplyWanted),
    /// How shall a saved reply be? With the name of the one that it replaces.
    EditReply(SavedReply, Option<String>),
    /// Shall this newsletter write no more?
    Leave(Box<LeavingOffer>),
}

/// `Session::area::<Asked>()`.
#[derive(Default)]
struct Asked {
    question: Option<Question>,
    /// Tells a question from the one before it.
    number: usize,
}

impl Session {
    pub fn put_question(&mut self, question: Question, cx: &mut Context<Self>) {
        let asked = self.area_mut::<Asked>();
        asked.question = Some(question);
        asked.number += 1;
        cx.notify();
    }

    pub fn end_question(&mut self, cx: &mut Context<Self>) {
        self.area_mut::<Asked>().question = None;
        cx.notify();
    }

    /// Makes a saved reply of a mail that the user wrote.
    pub fn keep_as_reply(&mut self, message: &Message, cx: &mut Context<Self>) {
        let reply = SavedReply {
            language: Language::current().tag().to_owned(),
            subject: Some(message.subject.clone()).filter(|subject| !subject.is_empty()),
            text: message.body.trim().to_owned(),
            ..SavedReply::default()
        };
        self.put_question(Question::EditReply(reply, None), cx);
    }

    /// Asks for another time for a letter that waits in the outbox.
    pub fn ask_time_of(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        let letter = self.writing.unsent.iter().find(|letter| letter.id == id);
        let Some(content) = letter.map(|letter| &letter.content) else {
            return;
        };
        let timing = Timing {
            subject: Some(content.mail.subject.clone()),
            at: content
                .plan
                .map(|plan| plan.at)
                .filter(|at| *at > Utc::now()),
            then: WhenChosen::Move(id),
        };
        self.put_question(Question::SendTime(timing), cx);
    }
}
