//! Sheets that ask one thing about a letter: when it goes out, which saved
//! reply, or whether to leave a newsletter.

mod choice_row;
mod host;
mod parts;
mod send_time;

use chrono::Utc;
use gpui::Context;
use letter_mail::OutgoingId;

pub use host::Host;
pub use send_time::{Timing, WhenChosen};

use crate::session::Session;

#[derive(Clone)]
pub enum Question {
    /// When does this letter go out?
    SendTime(Timing),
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
