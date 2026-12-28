//! How much of a mailbox is on this computer.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_mail::{FolderRole, MailError, MailFolder, MailStore};

/// One mailbox here against the same mailbox on its server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Holdings {
    pub local: u64,
    pub remote: u64,
    pub oldest: Option<DateTime<Utc>>,
    /// Drafts that wait to be finished.
    pub drafts: u64,
}

pub(super) fn read_holdings(
    store: &MailStore,
    folders: &[MailFolder],
) -> Result<HashMap<AccountId, Holdings>, MailError> {
    let mut known: HashMap<_, Holdings> = HashMap::new();
    for folder in folders {
        if known.contains_key(&folder.account) {
            continue;
        }
        let mut held = Holdings::default();
        for part in store.coverage(&folder.account)? {
            held.local += part.local;
            held.remote += part.remote.total;
            held.oldest = [held.oldest, part.oldest].into_iter().flatten().min();
            let is_drafts = |folder: &&MailFolder| {
                folder.id == part.folder && folder.role == FolderRole::Drafts
            };
            if folders.iter().any(|folder| is_drafts(&folder)) {
                held.drafts += part.local;
            }
        }
        known.insert(folder.account.clone(), held);
    }
    Ok(known)
}
