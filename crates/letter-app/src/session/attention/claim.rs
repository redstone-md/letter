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
    /// "Nothing certain. 4 unclear." Mail that may need the user is there, so no
    /// sentence of this page says "nothing" before it.
    NothingCertain {
        unclear: u64,
        /// Those that name a loss or a date.
        pressing: u64,
        /// What else keeps the page from being sure.
        doubt: Option<Box<Claim>>,
    },
    /// "Nothing needs an answer or a decision. All 12 mailboxes checked."
    Proved {
        mailboxes: usize,
        oldest: Option<DateTime<Utc>>,
        /// "Next: Thursday, certificate."
        next: Option<(DateTime<Utc>, String)>,
    },
}

impl Claim {
    /// Puts mail that is unclear first. That no mailbox is read at all says more
    /// than that.
    pub(super) fn with_unclear(self, unclear: u64, pressing: u64) -> Self {
        match self {
            Self::NotRead { others: 0, .. } => self,
            _ if unclear == 0 => self,
            Self::Proved { .. } => Self::NothingCertain {
                unclear,
                pressing,
                doubt: None,
            },
            doubt => Self::NothingCertain {
                unclear,
                pressing,
                doubt: Some(Box::new(doubt)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_never_said_before_mail_that_is_unclear() {
        let not_read = |others| Claim::NotRead {
            accounts: vec![AccountId::from_address("uni@host.example")],
            others,
        };
        let claim = not_read(11).with_unclear(4, 1);
        let expected = Claim::NothingCertain {
            unclear: 4,
            pressing: 1,
            doubt: Some(Box::new(not_read(11))),
        };
        assert_eq!(claim, expected);
        assert_eq!(not_read(11).with_unclear(0, 0), not_read(11));
        assert_eq!(not_read(0).with_unclear(4, 1), not_read(0));
    }
}
