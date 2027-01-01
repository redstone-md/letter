//! Turns a stored message into evidence for the rules.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
};

use chrono::NaiveTime;
use chrono_tz::Tz;
use letter_accounts::{Account, AccountId};
use letter_attention::{
    Evidence, Facts, FoundIn, MessageKey, PortError, Receiver, SentMail, Thread,
};
use letter_core::SignatureCheck;
use letter_mail::{
    FolderRole, LocalSignatureCheck, MailStore, MessageId, PendingMessage, ThreadMember,
};

use super::aliases::Aliases;
use crate::{app::spam_filter::SpamFilter, shared::zone::local_zone};

/// "By Friday" means until then (5.7).
const END_OF_WORK: NaiveTime = NaiveTime::from_hms_opt(18, 0, 0).expect("a time of the day");

/// Knows the mailboxes and their owner, whom every message is judged for.
pub struct EvidenceMaker {
    store: Arc<MailStore>,
    spam: Arc<SpamFilter>,
    aliases: Aliases,
    signatures: LocalSignatureCheck,
    /// What `look_up` found, until the message is judged.
    looked_up: Mutex<HashMap<MessageId, Option<Vec<SignatureCheck>>>>,
    owner: RwLock<Owner>,
}

struct Owner {
    accounts: Vec<Account>,
    time_zone: Tz,
}

impl EvidenceMaker {
    pub fn new(
        store: Arc<MailStore>,
        spam: Arc<SpamFilter>,
        aliases: Aliases,
        signatures: LocalSignatureCheck,
    ) -> Self {
        Self {
            store,
            spam,
            aliases,
            signatures,
            looked_up: Mutex::default(),
            owner: RwLock::new(Owner {
                accounts: Vec::new(),
                time_zone: local_zone(),
            }),
        }
    }

    /// Call it whenever an account is added, changed or removed.
    pub fn set_accounts(&self, accounts: Vec<Account>) {
        *self.owner.write().unwrap_or_else(PoisonError::into_inner) = Owner {
            accounts,
            time_zone: local_zone(),
        };
    }

    pub fn of(&self, message: &PendingMessage) -> Result<Evidence, PortError> {
        Ok(Evidence {
            key: message.key.clone(),
            arrival: message.arrival,
            found_in: found_in(message.role),
            is_outgoing: message.outgoing,
            receiver: self.receiver(&message.key),
            thread: self.thread(message)?,
            signatures: self.signatures(message),
            spam: self.spam.opinion(message),
            content: message.content.clone(),
        })
    }

    /// Learns which addresses are the user's from the mail of people he knows.
    pub fn learn(&self, evidence: &Evidence, facts: &Facts) -> Result<(), PortError> {
        self.aliases.learn(evidence, facts)
    }

    /// Asks the DNS about the sender, but only for a mailbox whose owner agreed.
    fn signatures(&self, message: &PendingMessage) -> Option<Vec<SignatureCheck>> {
        if !self.is_wanted(message) {
            return None;
        }
        let looked_up = self.looked_up().remove(&message.id);
        let Some(found) = looked_up else {
            return self.signatures.of(message);
        };
        // New mail is judged alone, without `keep_looked_up` before it.
        if let Some(checks) = &found {
            self.signatures.keep_new(message, checks);
        }
        found
    }

    /// Asks the DNS now, so that the next `of` for this message need not.
    pub fn look_up(&self, message: &PendingMessage) {
        let found = self.signatures.ask(message);
        self.looked_up().insert(message.id, found);
    }

    /// Keeps what `look_up` found, for a time when nobody has the answers any
    /// more.
    pub fn keep_looked_up(&self) {
        let looked_up = self.looked_up();
        let found = looked_up.iter();
        let found: Vec<_> = found
            .filter_map(|(id, checks)| Some((*id, checks.as_deref()?)))
            .collect();
        self.signatures.keep(&found);
    }

    fn looked_up(&self) -> MutexGuard<'_, HashMap<MessageId, Option<Vec<SignatureCheck>>>> {
        self.looked_up
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn is_wanted(&self, message: &PendingMessage) -> bool {
        !message.outgoing && self.is_checking(message.key.account())
    }

    /// Whether `of` asks the DNS for this message.
    pub fn may_wait(&self, message: &PendingMessage) -> bool {
        self.is_wanted(message) && LocalSignatureCheck::asks(message)
    }

    /// Whether signatures of this mailbox are checked on this computer.
    pub fn is_checking(&self, id: &AccountId) -> bool {
        let owner = self.owner.read().unwrap_or_else(PoisonError::into_inner);
        let mut accounts = owner.accounts.iter();
        accounts.any(|account| account.id == *id && account.checks_signatures)
    }

    fn receiver(&self, key: &MessageKey) -> Receiver {
        let owner = self.owner.read().unwrap_or_else(PoisonError::into_inner);
        let (receiving, others): (Vec<_>, Vec<_>) = owner
            .accounts
            .iter()
            .partition(|account| account.id == *key.account());
        let own_addresses = receiving
            .iter()
            .chain(&others)
            .flat_map(|account| account.own_addresses())
            .collect();
        let forwarders = receiving
            .iter()
            .flat_map(|account| &account.forwarders)
            .map(|address| address.to_lowercase())
            .collect();
        let account = receiving.first();
        Receiver {
            own_addresses,
            forwarders,
            reached_under: self.aliases.of(key.account()),
            imap_host: account.map_or_else(String::new, |account| account.imap.host.clone()),
            result_servers: account
                .map(|account| account.result_servers.clone())
                .unwrap_or_default(),
            has_no_results: account.is_some_and(|account| account.writes_no_results),
            time_zone: owner.time_zone,
            end_of_work: END_OF_WORK,
        }
    }

    fn thread(&self, message: &PendingMessage) -> Result<Thread, PortError> {
        // A report that mail was not delivered names it by its id only.
        let returned = message
            .content
            .failure
            .as_ref()
            .and_then(|failure| failure.message_id.as_deref());
        let returned = match returned {
            Some(id) => self
                .store
                .sent_as(message.key.account(), id)
                .map_err(PortError::unavailable)?,
            None => None,
        };
        let answered = message
            .thread
            .iter()
            .filter(|member| member.outgoing && member.is_ancestor)
            .max_by_key(|member| member.sent_at)
            .cloned();
        Ok(Thread {
            answers: returned.or(answered).map(sent),
            members: message.thread.iter().map(|it| it.key.clone()).collect(),
        })
    }
}

fn sent(member: ThreadMember) -> SentMail {
    SentMail {
        key: member.key,
        sent_at: member.sent_at,
    }
}

fn found_in(role: FolderRole) -> FoundIn {
    match role {
        FolderRole::Inbox => FoundIn::Inbox,
        FolderRole::Spam => FoundIn::Spam,
        FolderRole::Sent => FoundIn::Sent,
        FolderRole::Drafts | FolderRole::Archive | FolderRole::Trash | FolderRole::Other => {
            FoundIn::Other
        }
    }
}
