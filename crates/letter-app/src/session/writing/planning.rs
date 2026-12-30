//! "Send later": letters that wait in the outbox for a time that the user
//! chose.

use chrono::Utc;
use gpui::{App, Context};
use letter_mail::{MailError, OutgoingId, SendPlan};
use rust_i18n::t;

use super::sending::Recallable;
use crate::{
    app::dispatch::Dispatch,
    session::Session,
    shared::{dates::DateLabel, zone::elsewhere},
};

/// `tomorrow, 09:00`, and what the clocks show where the time was chosen.
pub fn plan_words(plan: SendPlan) -> String {
    let here = DateLabel::new(plan.at).return_words();
    match elsewhere(plan.at, plan.time_zone) {
        Some(there) => format!("{here} ({there})"),
        None => here,
    }
}

impl Session {
    /// Says when a letter goes out that was just written, with the way back.
    pub(super) fn confirm_plan(
        &mut self,
        id: OutgoingId,
        to: &str,
        plan: SendPlan,
        cx: &mut Context<Self>,
    ) {
        self.keep_way_back(move |session, cx| {
            let is_here = session.writing.unsent.iter().any(|letter| letter.id == id);
            if is_here {
                session.recall(id, cx);
            }
            is_here
        });
        let time = plan_words(plan);
        self.confirm(t!("outbox.planned", to = to, time = time), cx);
    }

    /// Gives a letter in the outbox another time. `then` hears whether it may
    /// have arrived already: only a word of the user sends it once more, which
    /// `may_repeat` stands for.
    pub fn plan_letter(
        &mut self,
        id: OutgoingId,
        plan: SendPlan,
        may_repeat: bool,
        cx: &mut Context<Self>,
        then: impl FnOnce(bool, &mut App) + 'static,
    ) {
        let letter = self.writing.unsent.iter().find(|letter| letter.id == id);
        let before = letter.and_then(|letter| letter.content.plan);
        let work = move |dispatch: &Dispatch| {
            let post = &dispatch.post;
            let moved = if may_repeat {
                post.plan_again(id, plan)
            } else {
                post.plan(id, plan)
            };
            Ok((moved, dispatch.unsent()?))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let (moved, unsent) = done.unzip();
            if let Some(unsent) = unsent {
                session.writing.note(unsent);
            }
            let is_doubted = matches!(moved, Some(Err(MailError::MayHaveArrived(_))));
            match moved {
                Some(Ok(())) => session.say_moved(id, before, plan, cx),
                Some(Err(MailError::TooLate(_))) => session.inform(t!("outbox.on_its_way"), cx),
                Some(Err(error)) if !is_doubted => session.report(error),
                _ => {}
            }
            cx.notify();
            cx.defer(move |cx| then(is_doubted, cx));
        });
    }

    fn say_moved(
        &mut self,
        id: OutgoingId,
        before: Option<SendPlan>,
        plan: SendPlan,
        cx: &mut Context<Self>,
    ) {
        self.call_for_letters(plan.at);
        let words = t!("outbox.moved", time = plan_words(plan));
        let Some(before) = before.filter(|before| before.at > Utc::now()) else {
            return self.inform(words, cx);
        };
        self.inform_undoable(words, cx, move |session, cx| {
            session.plan_letter(id, before, false, cx, |_, _| {});
        });
    }

    /// A letter that waits for its time goes out now, after the usual time to
    /// take it back.
    pub fn send_now(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        let undo_time = self.settings.sending.undo_time();
        let work = move |dispatch: &Dispatch| {
            let send_after = Utc::now() + undo_time;
            dispatch.post.release(id, send_after)?;
            Ok((send_after, dispatch.unsent()?))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let Some((send_after, unsent)) = done else {
                return;
            };
            session.writing.note(unsent);
            session.call_for_letters(send_after);
            let letter = session.writing.unsent.iter().find(|it| it.id == id);
            let Some(letter) = letter else {
                return session.inform(t!("outbox.on_its_way"), cx);
            };
            let to = letter.content.mail.recipients.first().cloned();
            let letter = Recallable {
                id,
                to: to.unwrap_or_default(),
            };
            session.offer_recall(letter, send_after, undo_time, cx);
        });
    }

    /// Takes a mail back that has no draft, such as the answer to an
    /// invitation.
    pub(super) fn recall_undrafted(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| {
            let is_back = dispatch.post.recall(id)?.is_some();
            Ok((is_back, dispatch.unsent()?))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let Some((is_back, unsent)) = done else {
                return;
            };
            session.writing.note(unsent);
            if is_back {
                session.forget_answer(id);
            }
            let words = if is_back {
                t!("outbox.taken_back")
            } else {
                t!("outbox.too_late")
            };
            session.inform(words, cx);
            session.reload(cx);
        });
    }
}
