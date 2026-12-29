//! Newsletters, offers and news of networks, one group for each sender.

use std::{cmp::Reverse, collections::HashMap};

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::Target;
use letter_mail::{
    FolderRole, ListFilter, MailError, MailScope, MailStore, MessageId, MessageSummary,
};

use super::{ENOUGH, GroupReader, Standing};
use crate::app::triage::{Fault, READING, WINDOW};

/// More senders than this nobody goes through.
const MOST: usize = 500;
const A_MONTH: u32 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newsletter {
    pub who: String,
    /// Everybody who writes to this list, the most frequent first.
    pub addresses: Vec<String>,
    pub account: AccountId,
    /// What a decision about it is written for.
    pub target: Target,
    pub mails: u32,
    pub opened: u32,
    pub last_at: DateTime<Utc>,
    pub newest: MessageId,
    pub standing: Standing,
}

impl Newsletter {
    /// How many come in a month, one at least.
    pub fn in_a_month(&self) -> u32 {
        let months = u32::try_from(WINDOW.num_days()).unwrap_or(A_MONTH) / A_MONTH;
        (self.mails + months / 2)
            .checked_div(months)
            .unwrap_or(1)
            .max(1)
    }
}

impl GroupReader {
    pub(super) fn newsletters(&self, since: DateTime<Utc>) -> Result<Vec<Newsletter>, Fault> {
        let mut found: Vec<Newsletter> = Vec::new();
        for sender in self.store.bulk_senders(&READING, since, MOST)? {
            let Some(row) = self.row(sender.newest)? else {
                continue;
            };
            let bulk = self.store.content(sender.newest)?.bulk;
            // Without the marks the gate would never let it be quiet.
            if bulk.list_id.is_none() && bulk.unsubscribe.is_none() {
                continue;
            }
            let target = match bulk.list_id {
                Some(list) => Target::Newsletter(list),
                None => Target::Sender(sender.address.to_lowercase()),
            };
            // Several people may write to one list.
            if let Some(known) = found.iter_mut().find(|known| known.target == target) {
                known.mails += sender.mails;
                known.opened += sender.opened;
                known.addresses.push(sender.address);
                if known.newest < sender.newest {
                    known.newest = sender.newest;
                    known.last_at = row.sent_at;
                }
                continue;
            }
            found.push(Newsletter {
                who: row.from.display_name().to_owned(),
                addresses: vec![sender.address],
                account: row.account,
                target,
                mails: sender.mails,
                opened: sender.opened,
                last_at: row.arrival.at.unwrap_or(row.sent_at),
                newest: sender.newest,
                standing: Standing::Undecided,
            });
        }
        found.retain(|group| group.mails as usize >= ENOUGH || is_decided(self, group));
        for group in &mut found {
            group.standing = match self.standing(&[group.newest])? {
                // The next issue is judged like any other mail, and still the
                // user has decided about it.
                Standing::Undecided => self.kept_visible(&group.target)?,
                known => known,
            };
        }
        // The most mail for each time that one was opened.
        found.sort_by_key(|group| {
            let for_each_opening = group.mails * 100 / (group.opened + 1);
            (Reverse(for_each_opening), Reverse(group.mails))
        });
        Ok(found)
    }

    /// The issues of one newsletter, the newest first.
    pub fn issues(
        &self,
        group: &Newsletter,
        since: DateTime<Utc>,
    ) -> Result<Vec<MessageSummary>, Fault> {
        let mut ids = Vec::new();
        for address in &group.addresses {
            self.issues_of(address, &mut ids)?;
        }
        ids.retain(|id| *id >= MessageId::first_of(since));
        ids.sort_unstable_by(|one, other| other.cmp(one));
        ids.dedup();
        Ok(self.store.rows_of(&ids)?)
    }

    fn issues_of(&self, address: &str, ids: &mut Vec<MessageId>) -> Result<(), Fault> {
        for role in [FolderRole::Inbox, FolderRole::Archive, FolderRole::Other] {
            let scope = MailScope::Role {
                account: None,
                role,
            };
            let filter = ListFilter {
                kinds: READING.to_vec(),
                sender: Some(address.to_owned()),
                ..ListFilter::default()
            };
            ids.extend(self.store.list_ids(&scope, &filter, None)?);
        }
        Ok(())
    }
}

/// One that is quiet stays in the list, however seldom it comes.
fn is_decided(reader: &GroupReader, group: &Newsletter) -> bool {
    let decided = reader.desk.decisions.agreement_about(group.target.clone());
    matches!(decided, Ok(Some(_)))
}

/// What the senders of lists call themselves, by the list. Of several who write
/// to one list the most frequent one names it.
pub fn names_of_lists(
    store: &MailStore,
    since: DateTime<Utc>,
) -> Result<HashMap<String, String>, MailError> {
    let mut names = HashMap::new();
    for sender in store.bulk_senders(&READING, since, MOST)? {
        let Some(list) = store.content(sender.newest)?.bulk.list_id else {
            continue;
        };
        if let Some(mail) = store.rows_of(&[sender.newest])?.pop() {
            let name = || mail.from.display_name().to_owned();
            names.entry(list).or_insert_with(name);
        }
    }
    Ok(names)
}
