//! How much of a mailbox is on this computer.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_mail::{FolderId, FolderRole, MailError, MailFolder, MailStore};

/// One mailbox here against the same mailbox on its server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Holdings {
    pub local: u64,
    pub remote: u64,
    /// Unread messages on the server, without spam and trash.
    pub unread: u64,
    pub oldest: Option<DateTime<Utc>>,
    /// Sent mail tells whom the user knows. While some of it is missing here,
    /// nobody can be called a stranger.
    pub is_sent_read: bool,
    /// Whether all drafts of the server are here.
    pub are_drafts_read: bool,
}

/// What the servers have, folder by folder.
#[derive(Debug, Default)]
pub(super) struct Stock {
    pub accounts: HashMap<AccountId, Holdings>,
    /// Messages of a folder that are not here yet.
    pub missing: HashMap<FolderId, u64>,
}

pub(super) fn read_holdings(store: &MailStore, folders: &[MailFolder]) -> Result<Stock, MailError> {
    let mut stock = Stock::default();
    for folder in folders {
        if stock.accounts.contains_key(&folder.account) {
            continue;
        }
        let mut held = Holdings {
            is_sent_read: true,
            are_drafts_read: true,
            ..Holdings::default()
        };
        // An archive that holds all mail counts the inbox once more.
        let (mut filed, mut archived) = (0, 0);
        for part in store.coverage(&folder.account)? {
            held.local += part.local;
            held.remote += part.remote.total;
            held.oldest = [held.oldest, part.oldest].into_iter().flatten().min();
            let missing = part.remote.total.saturating_sub(part.local);
            // The last few may be mail that the server cannot deliver.
            let is_missing = missing > 0 && part.remote.compared_at.is_none();
            if is_missing {
                stock.missing.insert(part.folder, missing);
            }
            let is_read = part.remote.uid_next > 0 && !is_missing;
            let role = folders.iter().find(|folder| folder.id == part.folder);
            match role.map(|folder| folder.role) {
                Some(FolderRole::Sent) => held.is_sent_read = is_read,
                Some(FolderRole::Drafts) => held.are_drafts_read = is_read,
                Some(FolderRole::Inbox | FolderRole::Other) => filed += part.remote.unseen,
                Some(FolderRole::Archive) => archived += part.remote.unseen,
                _ => {}
            }
        }
        held.unread = archived.max(filed);
        stock.accounts.insert(folder.account.clone(), held);
    }
    Ok(stock)
}

/// The accounts whose sent mail is not here yet.
pub(super) fn without_sent(store: &MailStore) -> Result<HashSet<AccountId>, MailError> {
    let accounts = read_holdings(store, &store.folders(None)?)?.accounts;
    let unread = accounts.into_iter().filter(|(_, held)| !held.is_sent_read);
    Ok(unread.map(|(account, _)| account).collect())
}
