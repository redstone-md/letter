use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use letter_attention::{
    Approval, ApprovalId, Approvals, DecisionId, Ledger, NewApproval, NewDecision, Party,
    PortError, Target,
};

use crate::ledger::Book;

/// Approved texts in memory. Their decisions stand in the book.
pub struct Texts {
    book: Arc<Book>,
    approvals: Mutex<Vec<Approval>>,
}

impl Texts {
    pub fn new(book: Arc<Book>) -> Self {
        Self {
            book,
            approvals: Mutex::default(),
        }
    }
}

impl Approvals for Texts {
    fn approve(&self, at: DateTime<Utc>, approval: &NewApproval) -> Result<DecisionId, PortError> {
        let keys = approval.texts.iter().flat_map(|text| text.keys.clone());
        let decision = NewDecision {
            by: approval.by,
            act: approval.act,
            target: Target::Text(keys.collect()),
        };
        let decision = self.book.decide(at, &decision)?;
        let mut approvals = self.approvals.lock().expect("approvals");
        for text in &approval.texts {
            let id = i64::try_from(approvals.len()).expect("few approvals") + 1;
            approvals.push(Approval {
                id: ApprovalId(id),
                decision,
                at,
                act: approval.act,
                party: approval.party.clone(),
                text: text.clone(),
                trial_until: approval.trial_until,
            });
        }
        Ok(decision)
    }

    fn approvals_of(&self, party: &Party, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError> {
        let mut approvals = self.approvals(now)?;
        approvals.retain(|approval| approval.party == *party);
        Ok(approvals)
    }

    fn approvals(&self, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError> {
        let journal = self.book.journal(usize::MAX)?;
        let stands = |id: DecisionId| {
            let decision = journal.iter().find(|decision| decision.id == id);
            decision.is_some_and(|decision| decision.undone_at.is_none())
        };
        let approvals = self.approvals.lock().expect("approvals");
        let kept = approvals.iter().rev().filter(|approval| {
            stands(approval.decision) && approval.trial_until.is_none_or(|until| until > now)
        });
        Ok(kept.cloned().collect())
    }
}
