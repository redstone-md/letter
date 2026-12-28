use chrono::{DateTime, Utc};
use letter_core::PortError;

use crate::model::{
    approval::{Approval, NewApproval},
    decision::DecisionId,
    parties::Party,
};

/// The texts that the user decided about, with the bounds of each. They live
/// and end with their decision: `Ledger::undo` takes them back.
pub trait Approvals: Send + Sync {
    /// Writes one decision about `Target::Text` with the keys of all texts, and
    /// the texts under it, in one transaction.
    fn approve(&self, at: DateTime<Utc>, approval: &NewApproval) -> Result<DecisionId, PortError>;

    /// Texts of a party whose decision stands, the newest first. Trials that
    /// are over are left out; joined domains are one party.
    fn approvals_of(&self, party: &Party, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError>;

    /// The same for every party, for settings and the journal.
    fn approvals(&self, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError>;
}
