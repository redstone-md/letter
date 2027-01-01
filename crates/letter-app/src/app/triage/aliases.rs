//! Addresses the user can be reached under and never named in the settings: an
//! old mailbox that sends everything on, an alias of the provider.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, PoisonError, RwLock},
};

use chrono::Utc;
use letter_accounts::AccountId;
use letter_attention::{
    Evidence, Facts, FoundIn, MessageKey, Place, PortError, REASON, Relation, SignalLog, Standing,
};
use letter_mail::MailStore;
use letter_work::WorkStore;

use super::{affected::Affected, repair::all};

/// The notes are "reached/<account>/<address> <sender>".
const NOTES: &str = "reached";
/// One friend may have written to somebody else and hidden the user.
const ENOUGH_SENDERS: usize = 2;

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
        let notes = known.iter().filter_map(|name| name.strip_prefix(&prefix));
        let mut senders: HashMap<&str, usize> = HashMap::new();
        for (address, _) in notes.filter_map(|note| note.split_once(' ')) {
            *senders.entry(address).or_default() += 1;
        }
        senders.retain(|_, count| *count >= ENOUGH_SENDERS);
        senders.into_keys().map(str::to_owned).collect()
    }

    /// Two people the user knows each wrote to one address alone, and it came
    /// here: it is his. Mail in Spam for somebody else is judged again then.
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
        let account = evidence.key.account();
        let address = to.email.to_lowercase();
        let name = note(account, &format!("{address} {}", facts.sender.address));
        let is_noted = |notes: &HashSet<String>| notes.contains(&name);
        if is_noted(&self.known.read().unwrap_or_else(PoisonError::into_inner)) {
            return Ok(());
        }
        let was_known = self.of(account).contains(&address);
        self.work.note(&[(name.clone(), Utc::now())])?;
        let mut known = self.known.write().unwrap_or_else(PoisonError::into_inner);
        known.insert(name);
        drop(known);
        if !was_known && self.of(account).contains(&address) {
            self.affected.add(self.held_for_address()?);
        }
        Ok(())
    }

    /// What stands in Spam with the sign that it is for somebody else.
    fn held_for_address(&self) -> Result<Vec<MessageKey>, PortError> {
        const WORDS: [&str; 2] = [r#""to_somebody_else""#; 2];
        let page = |below, limit| {
            let kind = (REASON, WORDS);
            self.store.list_saying(Place::Spam, below, kind, limit)
        };
        all(page).map_err(PortError::unavailable)
    }
}

fn note(account: &AccountId, address: &str) -> String {
    format!("{NOTES}/{account}/{}", address.to_lowercase())
}
