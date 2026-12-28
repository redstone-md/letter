//! The one sentence for a time without open cases.

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;

/// What may be said when nothing needs me (section 7.1). The first one that
/// applies, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// "2 messages have no place."
    BalanceOff {
        count: u64,
    },
    /// "14 mails came and were not examined yet."
    Unexamined {
        count: u64,
        is_disk_full: bool,
    },
    NoMailbox,
    /// "Nothing in 11 mailboxes. uni was last checked on 3 May."
    NotRead {
        accounts: Vec<AccountId>,
        others: usize,
    },
    /// "Letter was closed from 23:10 to 08:40. Catching up, 3 of 12."
    WasClosed {
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        read: usize,
        total: usize,
    },
    /// "Nothing found so far. History read back to March 2024, 41 %."
    HistoryIncomplete {
        read: u64,
        total: u64,
    },
    /// "Nothing certain. 4 unclear."
    NothingCertain {
        unclear: u64,
    },
    /// "Nothing needs an answer or a decision. All 12 mailboxes checked."
    Proved {
        mailboxes: usize,
        oldest: Option<DateTime<Utc>>,
        /// "Next: Thursday, certificate."
        next: Option<(DateTime<Utc>, String)>,
    },
}
