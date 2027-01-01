//! How a command is taken back.

use std::sync::PoisonError;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Case, CaseState, ClosedBy, Decision, DecisionId, Ledger, MessageKey, PortError,
    ReturnItem, Returns, Target,
};
use letter_spam::Verdict;

use super::{
    Fault,
    command::{Command, Receipt},
    decisions::Decisions,
};

impl Decisions {
    /// Stores that a command does not stand any more, whatever arrived since.
    /// Whoever calls it calls `follow_undone` next.
    pub fn take_back(&self, receipt: &Receipt) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.work.together(|| self.restore(receipt, Utc::now()))?
    }

    /// Lets the mail of a command that was taken back stand as it did before.
    pub fn follow_undone(&self, receipt: &Receipt) -> Result<(), Fault> {
        // A mail that came since has perhaps set a nearer date, which the case
        // as it stood before does not know.
        let mut messages = receipt.before.messages.clone();
        for case in &receipt.before.cases {
            let case = self.work.case(case.id())?;
            messages.extend(case.into_iter().flat_map(|case| case.messages));
        }
        let judged = self
            .repair
            .place_again(&messages)
            .and_then(|()| self.follow(receipt));
        if let Err(error) = judged {
            tracing::warn!(%error, "a command is taken back and its mail waits to be judged again");
            self.repair.later(messages);
        }
        Ok(())
    }

    /// Writes everything as it stood before the command. The cases come first:
    /// a program that ends in between must not leave one closed.
    pub(super) fn restore(&self, receipt: &Receipt, now: DateTime<Utc>) -> Result<(), Fault> {
        let before = &receipt.before;
        let makes_case = matches!(
            receipt.command,
            Command::NeedsMe | Command::AlwaysForward | Command::ChangeDate(_)
        );
        if makes_case && matches!(receipt.item, ReturnItem::Mail(_)) {
            for key in &before.messages {
                self.work.detach(key)?;
            }
        }
        for case in &before.cases {
            self.work.restore(case)?;
            // The answer of the user, read just before, had closed it already.
            // Whoever takes Done back wants to see it all the same.
            if receipt.command == Command::Done
                && let Some(case) = self.work.case(case.id())?
                && case.state == CaseState::Done
            {
                self.reopen(&case, Act::Done, now)?;
            }
        }
        match &before.wait {
            Some(wait) => {
                self.work.put_away(now, wait)?;
            }
            None => self.comeback.end(&receipt.item, now)?,
        }
        // The journal may have taken it back already, lesson and all.
        let is_forgotten = match before.decisions.last() {
            Some(id) => self.is_undone(*id)?,
            None => false,
        };
        self.work.undo_together(&before.decisions, now)?;
        if let Some((key, verdict)) = before.lesson.as_ref().filter(|_| !is_forgotten)
            && let Some(id) = self.store.ids_of(key)?.first()
        {
            self.spam.forget(&self.store.message(*id)?, *verdict)?;
        }
        Ok(())
    }

    /// Takes back one line of the journal, also after a restart. A case that
    /// was closed or put away with it needs me again. What went to a server
    /// with it is for `Dispatch::moves_of`.
    pub fn undo_decision(&self, id: DecisionId) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Utc::now();
        let line = self.work.decision_by_id(id)?;
        let line = line.ok_or_else(|| PortError::NotFound(format!("decision {}", id.0)))?;
        if line.undone_at.is_some() {
            return Ok(());
        }
        let agreement = self.agreement_in(&line)?;
        self.work.undo(id, now)?;
        if let Some(agreement) = agreement {
            return self.follow_withdrawal(&agreement, now);
        }
        let act = line.content.act;
        let item = match &line.content.target {
            Target::Case(case) => {
                if let Some(case) = self.work.case(*case)? {
                    self.reopen(&case, act, now)?;
                    self.repair.place_again(&case.messages)?;
                }
                Some(ReturnItem::Case(*case))
            }
            Target::Mail(key) => {
                if act == Act::NeedsMe {
                    self.end_made_case(key)?;
                }
                self.unlearn(&line, key)?;
                Some(ReturnItem::Mail(key.clone()))
            }
            _ => None,
        };
        if let Some(item) = item.filter(|_| act == Act::Later) {
            self.comeback.end(&item, now)?;
        }
        self.judge_again(&line.content.target, now)
    }

    fn is_undone(&self, id: DecisionId) -> Result<bool, Fault> {
        let line = self.work.decision_by_id(id)?;
        Ok(line.is_some_and(|line| line.undone_at.is_some()))
    }

    /// The case that the user made of a mail goes with the decision, unless
    /// other mail joined it. The rules open it again when they see one.
    fn end_made_case(&self, key: &MessageKey) -> Result<(), Fault> {
        let case = self.work.case_of(key)?;
        let is_made = |case: &Case| {
            case.state == CaseState::NeedsMe && case.messages.iter().all(|other| other == key)
        };
        if case.as_ref().is_some_and(is_made) {
            self.work.detach(key)?;
        }
        Ok(())
    }

    /// The filter forgets what it learned with this decision. It learned only
    /// from the last mail of those that were decided about at once.
    fn unlearn(&self, line: &Decision, key: &MessageKey) -> Result<(), Fault> {
        let verdict = match line.content.act {
            Act::Spam => Verdict::Spam,
            Act::NotSpam | Act::StayVisible => Verdict::Wanted,
            _ => return Ok(()),
        };
        let next = self.work.decision_by_id(DecisionId(line.id.0 + 1))?;
        let has_later = next.is_some_and(|next| {
            next.at == line.at
                && next.content.act == line.content.act
                && matches!(next.content.target, Target::Mail(_))
        });
        if has_later {
            return Ok(());
        }
        if let Some(id) = self.store.ids_of(key)?.first() {
            let message = self.store.message(*id)?;
            if !message.outgoing {
                self.spam.forget(&message, verdict)?;
                self.judge_alike(key)?;
            }
        }
        Ok(())
    }

    fn reopen(&self, case: &Case, act: Act, now: DateTime<Utc>) -> Result<(), Fault> {
        let is_settled = matches!(act, Act::Done | Act::Later);
        if is_settled && case.state != CaseState::NeedsMe {
            let state = CaseState::NeedsMe;
            self.work.set_state(case.id, state, ClosedBy::You, now)?;
        }
        Ok(())
    }
}
