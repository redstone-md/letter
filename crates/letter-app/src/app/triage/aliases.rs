//! Addresses the user can be reached under and never named in the settings: an
//! old mailbox that sends everything on, an alias of the provider.

use std::{
    collections::HashSet,
    sync::{Arc, PoisonError, RwLock},
};

use chrono::Utc;
use letter_accounts::AccountId;
use letter_attention::{Evidence, Facts, FoundIn, Place, PortError, Relation, SignalLog, Standing};
use letter_mail::{MailScope, MailStore};
use letter_work::WorkStore;

use super::affected::Affected;

/// The notes are "reached/<account>/<address>".
const NOTES: &str = "reached";
/// Mail in Spam that is judged again, the newest.
const LOOKED_THROUGH: usize = 2000;

pub struct Aliases {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    affected: Arc<Affected>,
    known: RwLock<HashSet<String>>,
}

impl Aliases {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>, affected: Arc<Affected>) -> Self {
        let notes = work.signals().unwrap_or_else(|error| {
            tracing::warn!(%error, "the addresses the user is reached under are not known");
            Default::default()
        });
        let known = notes.into_keys().filter(|name| name.starts_with(NOTES));
        Self {
            known: RwLock::new(known.collect()),
            store,
            work,
            affected,
        }
    }

    pub fn of(&self, account: &AccountId) -> Vec<String> {
        let prefix = note(account, "");
        let known = self.known.read().unwrap_or_else(PoisonError::into_inner);
        let addresses = known.iter().filter_map(|name| name.strip_prefix(&prefix));
        addresses.map(str::to_owned).collect()
    }

    /// Somebody the user knows wrote to one address alone, and it came here: it
    /// is his. Mail to it that stands in Spam is judged again.
    pub fn learn(&self, evidence: &Evidence, facts: &Facts) -> Result<(), PortError> {
        let content = &evidence.content;
        let [to] = content.to.as_slice() else {
            return Ok(());
        };
        let is_from_a_friend = matches!(facts.sender.relation, Relation::KnownPerson { .. })
            || facts.sender.relation.is_known() && facts.sender.standing == Standing::Proven;
        let is_telling = is_from_a_friend
            && !evidence.is_outgoing
            && evidence.found_in != FoundIn::Spam
            && content.cc.is_empty()
            && content.bulk.list_id.is_none()
            && to.email.contains('@')
            && !to.is(&content.sender().email)
            && !evidence.receiver.is_mine(&to.email);
        if !is_telling {
            return Ok(());
        }
        let name = note(evidence.key.account(), &to.email);
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        if known.contains(&name) {
            return Ok(());
        }
        self.work.note(&[(name.clone(), Utc::now())])?;
        known.insert(name);
        drop(known);
        let spam = MailScope::Place {
            account: Some(evidence.key.account().clone()),
            place: Place::Spam,
        };
        let rows = self.store.list_below(&spam, None, LOOKED_THROUGH);
        let rows = rows.map_err(PortError::unavailable)?;
        self.affected.add(rows.into_iter().map(|row| row.key));
        Ok(())
    }
}

fn note(account: &AccountId, address: &str) -> String {
    format!("{NOTES}/{account}/{}", address.to_lowercase())
}
