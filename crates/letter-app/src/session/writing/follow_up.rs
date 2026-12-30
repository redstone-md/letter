//! What happens once a letter is out: its case is done, or something comes back
//! when nobody answers. It is written down with the letter and carried out when
//! that is out.

use chrono::{TimeDelta, Utc};
use gpui::Context;
use letter_attention::{CaseDraft, CaseId, ReturnItem, wait_after_sending};
use letter_mail::OutgoingId;
use rust_i18n::t;

use crate::{
    app::{
        dispatch::{Dispatch, FollowUp, PATIENCE, Seen, SentLetter, Waiting},
        triage::{Command, Wait},
    },
    session::{Session, attention::Given},
    shared::zone::local_zone,
};

/// What the user chooses between (sections 5.4 and 14.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSending {
    Close,
    /// Away until they answer, and back at a date at the latest.
    Wait,
    /// The case stays on Now; without a case nothing happens.
    Keep,
}

impl AfterSending {
    /// The usual end of a case. One with a date or a loss is never put away by
    /// an answer alone.
    pub fn usual(case: &CaseDraft) -> Self {
        if case.is_settled_by_mail() {
            Self::Close
        } else {
            Self::Keep
        }
    }
}

impl Session {
    /// Goes on with letters that went out before the board was read.
    pub(in crate::session) fn follow_up_early(&mut self, cx: &mut Context<Self>) {
        for sent in std::mem::take(&mut self.writing.unfollowed) {
            self.follow_up(&sent, cx);
        }
    }

    /// Does what the line above the letter said, now that it is out. The wish
    /// stays with the letter until that is written down.
    pub(in crate::session) fn follow_up(&mut self, sent: &SentLetter, cx: &mut Context<Self>) {
        // Every round of the outbox names a letter whose wish is open. One that
        // another version of the program wrote stays for that version.
        let Some(wish) = sent.follow_up.as_deref().and_then(FollowUp::read) else {
            return;
        };
        if self.writing.following.contains(&sent.id) {
            return;
        }
        if !self.attention.is_read {
            // What is open is not known yet, right after the start.
            let is_noted = self.writing.unfollowed.iter().any(|it| it.id == sent.id);
            if !is_noted {
                self.writing.unfollowed.push(sent.clone());
            }
            return;
        }
        let step = self.next_step(wish, sent);
        self.writing.following.insert(sent.id);
        match step {
            Step::Decide(item, command) => {
                let given = self.decide_listed(item, command, Vec::new(), None, cx);
                self.end_wish(sent.id, Some(given), cx);
            }
            Step::Close(case, seen) => self.close_answered(case, seen, sent, cx),
            Step::Nothing => self.end_wish(sent.id, None, cx),
            Step::WaitForCopy => {
                self.writing.following.remove(&sent.id);
                self.call_for_letters(Utc::now() + COPY_ASKED);
            }
            Step::Impossible => {
                self.tell(t!("outbox.no_reminder", subject = sent.subject), cx);
                self.end_wish(sent.id, None, cx);
            }
        }
    }

    /// Closes the case that a letter answered. Whatever joined it since the
    /// letter was written has not been answered by it.
    fn close_answered(
        &mut self,
        case: CaseId,
        seen: Option<Seen>,
        sent: &SentLetter,
        cx: &mut Context<Self>,
    ) {
        let (id, subject) = (sent.id, sent.subject.clone());
        let look = move |dispatch: &Dispatch| Ok(dispatch.seen(case)?);
        self.write_down(look, cx, move |session, now, cx| {
            let Some(now) = now else {
                session.writing.following.remove(&id);
                return;
            };
            let holds = now.is_some_and(|now| seen.is_some_and(|seen| seen.still_holds(now)));
            let given = holds.then(|| {
                let item = ReturnItem::Case(case);
                session.decide_listed(item, Command::Done, Vec::new(), None, cx)
            });
            if now.is_some() && !holds {
                session.tell(t!("outbox.case_has_news", subject = subject), cx);
            }
            session.end_wish(id, given, cx);
        });
    }

    /// Nothing is left to do for the letter once `given` is written down.
    fn end_wish(&mut self, id: OutgoingId, given: Option<Given>, cx: &mut Context<Self>) {
        let end = move |dispatch: &Dispatch| {
            let is_done = given.is_none_or(|given| given.stands());
            if is_done {
                dispatch.followed_up(id)?;
            }
            Ok(is_done)
        };
        self.write_down(end, cx, move |session, is_done, _| {
            if is_done != Some(true) {
                session.writing.following.remove(&id);
            }
        });
    }

    fn next_step(&self, wish: FollowUp, sent: &SentLetter) -> Step {
        // Somebody settled the case before the letter was out.
        let is_open = |id| self.open_case(&ReturnItem::Case(id)).is_some();
        if wish.case().is_some_and(|id| !is_open(id)) {
            return Step::Nothing;
        }
        let (what, until) = match wish {
            FollowUp::Keep(_) => return Step::Nothing,
            FollowUp::Close(case, seen) => return Step::Close(case, seen),
            FollowUp::Settle(key) => {
                let item = ReturnItem::Mail(key);
                return match self.attention.unclear_entry(&item) {
                    Some(_) => Step::Decide(item, Command::Done),
                    None => Step::Nothing,
                };
            }
            FollowUp::Wait { what, until } => (what, until),
        };
        let item = match what {
            Waiting::Case(case) => ReturnItem::Case(case),
            Waiting::Mail(key) => ReturnItem::Mail(key),
            Waiting::Letter => match &sent.key {
                Some(key) => ReturnItem::Mail(key.clone()),
                None if sent.is_copy_due => return Step::WaitForCopy,
                None => return Step::Impossible,
            },
        };
        // Planned or offline it may have left later than the wait was to end.
        let until = wait_after_sending(until, Utc::now(), PATIENCE, local_zone());
        // The date of a case may have come nearer meanwhile.
        let due = self.open_case(&item).and_then(|case| case.due.at());
        if due.is_some_and(|due| until >= due) {
            return Step::Nothing;
        }
        let wait = Wait {
            until,
            until_answer: true,
            note: String::new(),
        };
        Step::Decide(item, Command::Later(wait))
    }
}

/// What a sent letter leads to.
enum Step {
    Decide(ReturnItem, Command),
    Close(CaseId, Option<Seen>),
    Nothing,
    /// Its copy among the sent mail has to be here first.
    WaitForCopy,
    /// There is no copy that a reminder could stand at.
    Impossible,
}

/// The copy of a sent letter is looked for again after this time.
const COPY_ASKED: TimeDelta = TimeDelta::seconds(30);
