//! Which connected program read how much mail, for the journal.

use std::collections::BTreeSet;

use chrono::NaiveDate;

use crate::{AccountId, PortError};

/// What one answer to a connected program used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessUse {
    pub searches: u32,
    /// Messages whose text was handed over; rows of a list do not count.
    pub mails: u32,
    /// Every account that the answer named mail of.
    pub accounts: BTreeSet<AccountId>,
}

/// One line of the journal: a program and a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessDay {
    /// The name the program gave itself. It proves nothing.
    pub program: String,
    pub day: NaiveDate,
    pub total: AccessUse,
}

/// Remembers what connected programs read. `letter-modules` writes it, and
/// `letter-work` implements it on `work.db`.
pub trait AccessLog: Send + Sync {
    /// Adds to the line of the day. Every call adds, so it is made once for an
    /// answer, before the answer goes out: what cannot be noted is not handed
    /// over.
    fn note(&self, program: &str, day: NaiveDate, used: &AccessUse) -> Result<(), PortError>;

    /// The lines of this day and later ones, the newest first.
    fn since(&self, day: NaiveDate) -> Result<Vec<AccessDay>, PortError>;
}
