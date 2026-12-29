//! What the store finds, away from the interface.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{Ledger, Standing, read_records, registrable_or_self};
use letter_core::Place;
use letter_mail::{Chip, FolderRole, FoundFile, MailStore, People, SearchQuery, SearchResults};

use crate::app::services::Services;

/// Files, mails and people that are shown; the rest is in the list.
const FILES: usize = 3;
const MAILS: usize = 8;
const PEOPLE: usize = 3;

/// Where a mail lies that nobody wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    Spam,
    Trash,
}

impl Out {
    fn of(place: Place, role: FolderRole) -> Option<Self> {
        match role {
            FolderRole::Trash => Some(Self::Trash),
            FolderRole::Spam => Some(Self::Spam),
            _ => (place == Place::Spam).then_some(Self::Spam),
        }
    }
}

pub struct FileHit {
    pub file: FoundFile,
    pub from: String,
    pub account: AccountId,
    pub at: DateTime<Utc>,
    pub out: Option<Out>,
    /// Files of others are opened from their mail, which says who sent them.
    pub is_proven: bool,
}

pub struct PersonHit {
    pub name: String,
    pub email: String,
    pub organisation: Option<String>,
    pub mails: u64,
    /// There are more than were counted.
    pub has_more: bool,
}

/// The answer to one query.
#[derive(Default)]
pub struct Found {
    pub results: SearchResults,
    /// One for each mail of the results.
    pub outs: Vec<Option<Out>>,
    pub files: Vec<FileHit>,
    pub people: Vec<PersonHit>,
}

/// One search. A newer one makes it stop at the next step.
pub struct Search {
    pub query: SearchQuery,
    /// Whose addresses come first.
    pub account: Option<AccountId>,
    pub number: usize,
    pub newest: Arc<AtomicUsize>,
}

impl Search {
    fn is_outdated(&self) -> bool {
        self.newest.load(Ordering::Relaxed) != self.number
    }

    /// `None` when nobody waits for it any more.
    pub fn run(&self, services: &Services) -> anyhow::Result<Option<Found>> {
        if self.is_outdated() {
            return Ok(None);
        }
        let store = &services.store;
        let results = store.find(&self.query, MAILS)?;
        if self.is_outdated() {
            return Ok(None);
        }
        let ids: Vec<_> = results.messages.iter().map(|mail| mail.id).collect();
        let outlines = store.outlines_of(&ids)?.messages;
        let outs = ids.iter().map(|id| {
            let outline = outlines.iter().find(|outline| outline.id == *id)?;
            Out::of(outline.place, outline.role)
        });
        let outs = outs.collect();
        let files = results.files.iter().take(FILES);
        let files = files.map(|file| file_hit(file, store));
        let files = files.collect::<anyhow::Result<Vec<_>>>()?;
        let people = if self.query.chips.is_empty() {
            self.people(services)?
        } else {
            Vec::new()
        };
        Ok(Some(Found {
            results,
            outs,
            files,
            people,
        }))
    }

    fn people(&self, services: &Services) -> anyhow::Result<Vec<PersonHit>> {
        let typed = self.query.words.join(" ");
        let Some(account) = self.account.as_ref().filter(|_| !typed.is_empty()) else {
            return Ok(Vec::new());
        };
        let known = services.work.complete(&typed, account, PEOPLE)?;
        if known.is_empty() {
            return Ok(Vec::new());
        }
        let organisations = services.work.organisations()?;
        let mut people = Vec::new();
        for known in known {
            if self.is_outdated() {
                break;
            }
            let address = known.address;
            let domain = address.email.rsplit('@').next().unwrap_or_default();
            let domain = registrable_or_self(domain);
            let organisation = organisations.iter().find(|it| it.domains.contains(&domain));
            let mails = SearchQuery {
                chips: vec![Chip::Person(address.email.clone())],
                ..SearchQuery::default()
            };
            let mails = services.store.find(&mails, 1)?;
            people.push(PersonHit {
                name: address.display_name().to_owned(),
                organisation: organisation.map(|it| it.name.clone()),
                email: address.email,
                mails: mails.total,
                has_more: mails.has_more,
            });
        }
        Ok(people)
    }
}

fn file_hit(file: &FoundFile, store: &MailStore) -> anyhow::Result<FileHit> {
    let message = store.message(file.message)?;
    let outline = store.outlines_of(&[file.message])?.messages;
    let out = outline.first().and_then(|it| Out::of(it.place, it.role));
    let facts = read_records(&store.facts(file.message)?).facts;
    let is_proven = facts.is_some_and(|facts| facts.sender.standing == Standing::Proven);
    Ok(FileHit {
        file: file.clone(),
        from: message.from.display_name().to_owned(),
        account: message.account,
        at: message.sent_at,
        out,
        is_proven: is_proven || message.outgoing,
    })
}
