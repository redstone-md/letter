//! Undecided mail that its server is about to delete.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::KeptCopies as _;
use letter_mail::{FolderId, FolderRole, MailError, MailStore};
use letter_work::WorkStore;

use crate::app::triage::{Fault, PROVIDER_EMPTIES};

/// Mail that its server deletes within this time belongs in the digest.
const SOON: TimeDelta = TimeDelta::days(2);

/// How many mails a server deletes within two days. The date is the custom of
/// most providers, not a promise, so it is only believed of a folder whose old
/// mail did go.
pub(super) fn vanishing(
    store: &MailStore,
    work: &WorkStore,
    now: DateTime<Utc>,
) -> Result<u64, Fault> {
    let overdue: HashSet<_> = work.vanishing_before(now)?.into_iter().collect();
    let soon = work.vanishing_before(now + SOON)?.into_iter();
    let mut emptied: HashMap<AccountId, HashSet<FolderId>> = HashMap::new();
    let mut count = 0;
    for key in soon.filter(|key| !overdue.contains(key)) {
        let account = key.account();
        if !emptied.contains_key(account) {
            emptied.insert(account.clone(), emptied_by_server(store, account, now)?);
        }
        let folders = &emptied[account];
        let copies = store.copies_of(&key)?;
        let is_there = copies
            .iter()
            .any(|copy| copy.state.uid.is_some() && folders.contains(&copy.folder));
        count += u64::from(is_there);
    }
    Ok(count)
}

/// The folders for spam and trash that hold nothing older than their provider
/// would leave there.
fn emptied_by_server(
    store: &MailStore,
    account: &AccountId,
    now: DateTime<Utc>,
) -> Result<HashSet<FolderId>, MailError> {
    let folders = store.folders(Some(account))?.into_iter();
    let doomed = folders.filter(|it| matches!(it.role, FolderRole::Spam | FolderRole::Trash));
    let mut doomed: HashSet<_> = doomed.map(|folder| folder.id).collect();
    for folder in store.coverage(account)? {
        // What is old may still be on its way here.
        let is_read = folder.local >= folder.remote.total;
        let latest = now - PROVIDER_EMPTIES - SOON;
        if !is_read || folder.oldest.is_some_and(|oldest| oldest < latest) {
            doomed.remove(&folder.folder);
        }
    }
    Ok(doomed)
}
