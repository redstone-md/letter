//! How a command is taken back.

use std::sync::PoisonError;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Case, CaseState, ClosedBy, DecisionId, Ledger, PortError, ReturnItem, Returns, Target,
};

use super::{
    Fault,
    command::{Command, Receipt},
    decisions::Decisions,
};

/// Lines of the journal that can be taken back.
const JOURNAL: usize = 10_000;

impl Decisions {
    /// Takes a command back, whatever arrived since.
    pub fn undo(&self, receipt: &Receipt) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Utc::now();
        let before = &receipt.before;
        for id in before.decisions.iter().rev() {
            self.work.undo(*id, now)?;
        }
        let makes_case = matches!(receipt.command, Command::NeedsMe | Command::ChangeDate(_));
        if makes_case && matches!(receipt.item, ReturnItem::Mail(_)) {
            for key in &before.messages {
                self.work.detach(key)?;
            }
        }
        for case in &before.cases {
            self.work.restore(case)?;
        }
        match &before.wait {
            Some(wait) => {
                self.work.put_away(now, wait)?;
            }
            None => self.comeback.end(&receipt.item, now)?,
        }
        if let Some((id, verdict)) = before.lesson {
            self.spam.forget(&self.store.message(id)?, verdict)?;
        }
        self.follow(receipt)
    }

    /// Takes back one line of the journal, also after a restart. A case that
    /// was closed or put away with it needs me again.
    pub fn undo_decision(&self, id: DecisionId) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Utc::now();
        let lines = self.work.journal(JOURNAL)?;
        let line = lines.into_iter().find(|line| line.id == id);
        let line = line.ok_or_else(|| PortError::NotFound(format!("decision {}", id.0)))?;
        self.work.undo(id, now)?;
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
