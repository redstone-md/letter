//! Recent mail whose sender this computer may still prove.

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::SignatureVerdict;
use letter_mail::{FolderRole, MailError, MailScope, MessageId, PendingMessage};

use super::{Desk, Fault};

/// Three proven mails over 14 days make a sender known (5.6), and some write
/// once a month.
const LOOKED_BACK: TimeDelta = TimeDelta::days(60);
/// Without an answer of the DNS it is worth another try for so long.
const TRIED_AGAIN: TimeDelta = TimeDelta::days(1);
/// Messages of one mailbox for which one check asks the server.
const MOST: usize = 200;

impl Desk {
    /// Received messages that were never checked here, or lately without an
    /// answer. Their sources are needed for it.
    pub(super) fn unproven(
        &self,
        account: &AccountId,
        now: DateTime<Utc>,
    ) -> Result<Vec<MessageId>, Fault> {
        let scope = MailScope::Role {
            account: Some(account.clone()),
            role: FolderRole::Inbox,
        };
        let mut unproven = Vec::new();
        for row in self.store.list(&scope, MOST)? {
            if row.outgoing || row.state.uid.is_none() {
                continue;
            }
            match self.store.pending(row.id) {
                Ok(message) if is_open(&message, now) => unproven.push(row.id),
                Ok(_) | Err(MailError::MessageNotFound(_)) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(unproven)
    }
}

fn is_open(message: &PendingMessage, now: DateTime<Utc>) -> bool {
    let is_within = |limit| message.arrival.at.is_some_and(|at| now - at < limit);
    match &message.signatures {
        None => is_within(LOOKED_BACK),
        Some(checks) => {
            let mut verdicts = checks.iter().map(|check| check.verdict);
            is_within(TRIED_AGAIN) && verdicts.any(|it| it == SignatureVerdict::Unknown)
        }
    }
}
