//! Compares received mail with the sum of its places (17.1).

use letter_attention::MessageKey;
use letter_mail::MailStore;

use super::{Fault, repair::Repair};

/// What the last comparison found after everything was repaired.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Balance {
    /// Messages received by every account.
    pub received: u64,
    /// The sum of the six places.
    pub placed: u64,
    /// Messages of cases that stand somewhere else than their case.
    pub astray: Vec<MessageKey>,
}

impl Balance {
    /// Counts, and repairs what does not fit before it says so.
    pub fn check(store: &MailStore, repair: &Repair) -> Result<Self, Fault> {
        let mut balance = Self::count(store)?;
        if balance.received != balance.placed {
            let mended = store.mend_places()?;
            tracing::warn!(?balance, mended, "messages without a place");
            balance = Self::count(store)?;
        }
        balance.astray = repair.compare_cases()?;
        Ok(balance)
    }

    /// How many messages are not where they belong.
    pub fn missing(&self) -> u64 {
        let astray = u64::try_from(self.astray.len()).unwrap_or(u64::MAX);
        self.received.abs_diff(self.placed).saturating_add(astray)
    }

    /// Counts only.
    pub(super) fn count(store: &MailStore) -> Result<Self, Fault> {
        let places = store.place_counts(None)?;
        Ok(Self {
            received: store.received()?,
            placed: places.iter().map(|count| count.total).sum(),
            astray: Vec::new(),
        })
    }
}
