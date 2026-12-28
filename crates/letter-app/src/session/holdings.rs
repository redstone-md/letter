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
    /// Unread messages on the server, without spam and trash.
    pub unread: u64,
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
        // An archive that holds all mail counts the inbox once more.
        let (mut filed, mut archived) = (0, 0);
        for part in store.coverage(&folder.account)? {
            held.local += part.local;
            held.remote += part.remote.total;
            held.oldest = [held.oldest, part.oldest].into_iter().flatten().min();
            let role = folders.iter().find(|folder| folder.id == part.folder);
            match role.map(|folder| folder.role) {
                Some(FolderRole::Drafts) => held.drafts += part.local,
                Some(FolderRole::Inbox | FolderRole::Other) => filed += part.remote.unseen,
                Some(FolderRole::Archive) => archived += part.remote.unseen,
                _ => {}
            }
        }
        held.unread = archived.max(filed);
        known.insert(folder.account.clone(), held);
    }
    Ok(known)
}
