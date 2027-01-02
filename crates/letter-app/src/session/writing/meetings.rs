//! Yes, maybe or no to an invitation: a letter with Letter's own words, which
//! waits for the end of the undo time like every other.

use std::collections::HashMap;

use anyhow::anyhow;
use chrono::Utc;
use gpui::Context;
use letter_attention::CaseId;
use letter_core::Attendance;
use letter_mail::{AnswerError, MeetingAnswer, Message, MessageId, OutgoingId, Received};
use rust_i18n::t;

use super::Recallable;
use crate::{app::dispatch::Dispatch, session::Session};

/// `Session::area::<MeetingAnswers>()`: what was answered in this run. The mail
/// in Sent tells the rest.
#[derive(Default)]
struct MeetingAnswers(HashMap<MessageId, GivenAnswer>);

#[derive(Debug, Clone, Copy)]
struct GivenAnswer {
    attendance: Attendance,
    /// `None` while it is being written down.
    letter: Option<OutgoingId>,
}

/// An invitation and what the user says to it.
pub struct MeetingReply {
    pub attendance: Attendance,
    /// The meeting, in words that the organiser knows it by.
    pub title: String,
    pub time: String,
    /// The case that ends with the answer.
    pub case: Option<CaseId>,
}

impl MeetingReply {
    fn written(&self) -> MeetingAnswer {
        let title = &self.title;
        let (subject, text) = match self.attendance {
            Attendance::Accepted => ("meeting.mail.accepted", "meeting.mail.i_accept"),
            Attendance::Tentative => ("meeting.mail.tentative", "meeting.mail.i_may"),
            Attendance::Declined => ("meeting.mail.declined", "meeting.mail.i_decline"),
        };
        MeetingAnswer {
            attendance: self.attendance,
            subject: t!(subject, title = title).into_owned(),
            text: t!(text, title = title, time = self.time).into_owned(),
        }
    }
}

impl Session {
    /// What the user answered to this invitation just now, and whether it can
    /// be answered otherwise: not while the answer still waits to go out.
    pub fn given_answer(&self, invitation: MessageId) -> Option<(Attendance, bool)> {
        let answers = self.area::<MeetingAnswers>()?;
        let given = answers.0.get(&invitation)?;
        let waits = |id| self.writing.unsent.iter().any(|letter| letter.id == id);
        let is_out = given.letter.is_some_and(|id| !waits(id));
        Some((given.attendance, is_out))
    }

    /// Sends the answer. The words of the organiser's program stand in the
    /// source of the invitation, which is brought first if it is not here.
    pub fn answer_meeting(
        &mut self,
        message: &Message,
        reply: MeetingReply,
        cx: &mut Context<Self>,
    ) {
        let id = message.id;
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        if self.given_answer(id).is_some_and(|(_, is_out)| !is_out) {
            return;
        }
        let answers = &mut self.area_mut::<MeetingAnswers>().0;
        let given = GivenAnswer {
            attendance: reply.attendance,
            letter: None,
        };
        let before = answers.insert(id, given);
        cx.notify();
        let gateway = self.services.gateway.clone();
        let of = account.clone();
        let source = async move {
            let source = gateway.source(&of, id, &Received::default()).await;
            Ok(source.map(drop)?)
        };
        self.run(source, cx, move |session, source, cx| {
            if source.is_none() {
                return session.note_answer(id, before);
            }
            let undo_time = session.settings.sending.undo_time();
            let (answer, case) = (reply.written(), reply.case);
            let work = move |dispatch: &Dispatch| {
                let send_after = Utc::now() + undo_time;
                let answered = dispatch.answer_meeting(&account, id, &answer, send_after, case);
                let answered = answered.map_err(in_words)?;
                Ok((answered, send_after, dispatch.unsent()?))
            };
            session.write_down(work, cx, move |session, done, cx| {
                let Some((answered, send_after, unsent)) = done else {
                    return session.note_answer(id, before);
                };
                let letter = Some(answered.letter);
                session.note_answer(id, Some(GivenAnswer { letter, ..given }));
                session.writing.unsent = unsent;
                session.call_for_letters(send_after);
                let letter = Recallable {
                    id: answered.letter,
                    to: answered.to,
                };
                session.offer_recall(letter, send_after, undo_time, cx);
                session.reload(cx);
            });
        });
    }

    fn note_answer(&mut self, invitation: MessageId, given: Option<GivenAnswer>) {
        let answers = &mut self.area_mut::<MeetingAnswers>().0;
        match given {
            Some(given) => answers.insert(invitation, given),
            None => answers.remove(&invitation),
        };
    }

    /// The letter was taken back, and with it what it said.
    pub(super) fn forget_answer(&mut self, letter: OutgoingId) {
        let answers = &mut self.area_mut::<MeetingAnswers>().0;
        answers.retain(|_, given| given.letter != Some(letter));
    }
}

/// The user reads this in the bar above.
fn in_words(error: AnswerError) -> anyhow::Error {
    let words = match error {
        AnswerError::Mail(error) => return error.into(),
        AnswerError::NotAsked => t!("meeting.not_asked"),
        AnswerError::NoOrganiser => t!("meeting.no_organiser"),
        AnswerError::IsOrganiser => t!("meeting.is_organiser"),
        AnswerError::Cancelled { .. } => t!("meeting.cancelled"),
        AnswerError::Replaced { .. } => t!("meeting.replaced"),
        AnswerError::SourceMissing => t!("meeting.no_source"),
    };
    anyhow!(words.into_owned())
}
