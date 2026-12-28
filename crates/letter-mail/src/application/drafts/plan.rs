//! What a round has to do, decided without the network.

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::Account;

use super::Drafts;
use crate::domain::{
    error::MailError,
    stored_draft::{ServerCopy, WaitingDraft},
};

/// A draft in an open editor is uploaded after so long without a change.
const QUIET_TIME: TimeDelta = TimeDelta::minutes(2);
/// Undo comes within this time, and then the copies on the server are needed.
pub(super) const UNDO_TIME: TimeDelta = TimeDelta::minutes(1);
/// Copies are compared with the server so often, to learn what other programs
/// did to them.
const COMPARED_EVERY: TimeDelta = TimeDelta::hours(1);

/// What one round has to do.
pub(super) struct Plan {
    pub due: Vec<WaitingDraft>,
    /// A copy has to be looked for or removed.
    pub has_duties: bool,
    pub is_to_compare: bool,
    pub next: Option<DateTime<Utc>>,
}

impl Drafts {
    pub(super) async fn plan(
        &self,
        account: &Account,
        now: DateTime<Utc>,
    ) -> Result<Plan, MailError> {
        let id = account.id.clone();
        let (waiting, copies) = self
            .stored(move |drafts| Ok((drafts.waiting(&id)?, drafts.copies()?)))
            .await?;
        let memory = self.memory();
        let mut next = None;
        let mut later = |at: DateTime<Utc>| next = next.into_iter().chain([at]).min();
        let mut due = Vec::new();
        for draft in waiting {
            if memory.keeping_none.contains(&account.id)
                || memory.refused.get(&draft.id) == Some(&draft.changed_at)
            {
                continue;
            }
            let quiet_at = draft.changed_at + QUIET_TIME;
            // A change from the future comes from a clock that was set back.
            let is_typed = memory.open.contains(&draft.id) && draft.changed_at <= now;
            if is_typed && quiet_at > now {
                later(quiet_at);
            } else {
                due.push(draft);
            }
        }
        let mut has_duties = false;
        let mut has_copies = false;
        for draft in &copies {
            let is_here = |copy: &ServerCopy| copy.account == account.id;
            let here = draft.copies.iter().filter(|copy| is_here(copy));
            if here.clone().next().is_none() {
                continue;
            }
            has_copies = true;
            has_duties |= here.clone().any(|copy| copy.place.is_none())
                || draft.outdated(now - UNDO_TIME).iter().any(is_here);
            if let Some(at) = draft.discarded_at.filter(|at| *at + UNDO_TIME > now) {
                later(at + UNDO_TIME);
            }
        }
        let compared = memory.compared.get(&account.id);
        Ok(Plan {
            due,
            has_duties,
            is_to_compare: has_copies
                && compared.is_none_or(|at| (now - *at).abs() >= COMPARED_EVERY),
            next,
        })
    }
}
