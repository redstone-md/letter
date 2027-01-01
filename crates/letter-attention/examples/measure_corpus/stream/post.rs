//! Writes the mails of a stream as bytes, reads them back and knows their
//! threads.

use std::collections::HashMap;

use chrono::NaiveTime;
use letter_attention::{
    AccountId, Evidence, FoundIn, MessageKey, Receiver, SentMail, SpamOpinion, Thread,
};
use letter_core::AddressPattern;
use letter_mail::{MimeParser, ReadStage};

use super::{Fault, ZONE, desk::Mail, letter::Letter};
use crate::post::{BORDER, Envelope, raw_in};

/// The thread and the mails before it, of one mail.
struct Place {
    /// The id of the message.
    id: String,
    root: (String, String),
    ancestors: Vec<usize>,
}

pub struct Post {
    /// Every one belongs to the same user.
    accounts: Vec<String>,
    ids: HashMap<(String, String), usize>,
    threads: HashMap<(String, String), Vec<usize>>,
    places: Vec<Place>,
}

impl Post {
    pub fn new(accounts: Vec<String>) -> Self {
        Self {
            accounts,
            ids: HashMap::new(),
            threads: HashMap::new(),
            places: Vec::new(),
        }
    }

    pub fn accounts(&self) -> impl Iterator<Item = AccountId> {
        self.accounts
            .iter()
            .map(|address| AccountId::from_address(address))
    }

    /// Reads mail number `at`, the next one of the stream, without its thread.
    pub fn evidence(&mut self, letter: &Letter, at: usize) -> Result<Evidence, Fault> {
        let name = |id: &str| (letter.account.clone(), id.to_owned());
        let parent = letter.in_reply_to.as_deref();
        let known = parent.and_then(|id| self.ids.get(&name(id)).copied());
        let mut ancestors = Vec::new();
        if let Some(known) = known {
            ancestors.clone_from(&self.places[known].ancestors);
            ancestors.push(known);
        }
        let root = match (known, parent) {
            (Some(known), _) => self.places[known].root.clone(),
            (None, Some(id)) => name(id),
            (None, None) => name(&letter.message_id),
        };
        // The way back to the root, as the programs of the others write it.
        let ids = ancestors
            .iter()
            .map(|number| self.places[*number].id.clone());
        let mut references: Vec<String> = ids.collect();
        if let (None, Some(id)) = (known, parent) {
            references.push(id.to_owned());
        }
        self.ids.insert(name(&letter.message_id), at);
        self.threads.entry(root.clone()).or_default().push(at);
        self.places.push(Place {
            id: letter.message_id.clone(),
            root,
            ancestors,
        });

        let envelope = Envelope {
            to: &letter.to,
            at: letter.at,
            message_id: &letter.message_id,
            references: &references,
        };
        let raw = raw_in(&letter.sample, &envelope);
        let message = MimeParser
            .parse(raw.as_bytes(), Some(letter.at), ReadStage::Complete)
            .ok_or("the mail cannot be read")?;
        let account = AccountId::from_address(&letter.account);
        Ok(Evidence {
            key: MessageKey::of(account, &message.content),
            content: message.content,
            arrival: message.arrival,
            found_in: if letter.is_outgoing {
                FoundIn::Sent
            } else {
                FoundIn::Inbox
            },
            is_outgoing: letter.is_outgoing,
            receiver: self.receiver(&letter.account),
            thread: Thread::default(),
            signatures: None,
            spam: SpamOpinion::default(),
        })
    }

    /// Everything of the thread that came so far.
    pub fn thread(&self, at: usize, evidence: &Evidence, mails: &[Mail]) -> Thread {
        let place = &self.places[at];
        let account = &place.root.0;
        // A report that mail was not delivered names it by its id only.
        let failure = evidence.content.failure.as_ref();
        let returned = failure
            .and_then(|failure| failure.message_id.clone())
            .and_then(|id| self.ids.get(&(account.clone(), id)).copied());
        let is_mine = |number: &usize| {
            mails
                .get(*number)
                .is_some_and(|mail| mail.letter.is_outgoing)
        };
        let answered = place.ancestors.iter().rev().copied().find(is_mine);
        let answers = returned
            .filter(is_mine)
            .or(answered)
            .map(|number| SentMail {
                key: mails[number].evidence.key.clone(),
                sent_at: mails[number].letter.at,
            });
        let members = self.threads[&place.root]
            .iter()
            .filter(|number| **number != at)
            .filter_map(|number| mails.get(*number))
            .map(|mail| mail.evidence.key.clone());
        Thread {
            answers,
            members: members.collect(),
        }
    }

    fn receiver(&self, account: &str) -> Receiver {
        let others = self.accounts.iter().filter(|other| *other != account);
        let own = std::iter::once(account).chain(others.map(String::as_str));
        Receiver {
            own_addresses: own
                .map(|address| AddressPattern::from(address.to_owned()))
                .collect(),
            forwarders: Vec::new(),
            reached_under: Vec::new(),
            imap_host: "imap.me.example".into(),
            result_servers: vec![BORDER.into()],
            has_no_results: false,
            time_zone: ZONE,
            end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
        }
    }
}
