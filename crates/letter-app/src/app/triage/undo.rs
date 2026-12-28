//! How a command is taken back.

use std::sync::PoisonError;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Case, CaseState, ClosedBy, DecisionId, Ledger, PortError, ReturnItem, Returns, Target,
};

use super::{
    Fault,
    command::{Command, Receipt},
    consequences::JOURNAL,
    decisions::Decisions,
};

impl Decisions {
    /// Stores that a command does not stand any more, whatever arrived since.
    /// Whoever calls it calls `follow_undone` next.
    pub fn take_back(&self, receipt: &Receipt) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.restore(receipt, Utc::now())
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
        self.work.undo_together(&before.decisions, now)?;
        if let Some((key, verdict)) = &before.lesson
            && let Some(id) = self.store.ids_of(key)?.first()
        {
            self.spam.forget(&self.store.message(*id)?, *verdict)?;
        }
        Ok(())
    }

    /// Takes back one line of the journal, also after a restart. A case that
    /// was closed or put away with it needs me again.
    pub fn undo_decision(&self, id: DecisionId) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Utc::now();
        let lines = self.work.journal(JOURNAL)?;
        let line = lines.into_iter().find(|line| line.id == id);
        let line = line.ok_or_else(|| PortError::NotFound(format!("decision {}", id.0)))?;
        let agreement = self.agreement_in(&line)?;
        self.work.undo(id, now)?;
        if let Some(agreement) = agreement {
            return self.follow_withdrawal(&agreement, now);
        }
        let target = line.content.target;
        let item = match &target {
            Target::Case(case) => {
                if let Some(case) = self.work.case(*case)? {
                    self.reopen(&case, line.content.act, now)?;
                    self.repair.place_again(&case.messages)?;
                }
                Some(ReturnItem::Case(*case))
            }
            Target::Mail(key) => Some(ReturnItem::Mail(key.clone())),
            _ => None,
        };
        if let Some(item) = item.filter(|_| line.content.act == Act::Later) {
            self.comeback.end(&item, now)?;
        }
        self.judge_again(&target, now)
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
