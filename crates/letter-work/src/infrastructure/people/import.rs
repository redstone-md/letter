//! Takes a vCard file over into the address book.

use std::collections::{HashMap, HashSet};

use letter_core::PortError;
use letter_mail::PersonId;
use rusqlite::Connection;
use thiserror::Error;

use super::{
    book::Book,
    cards::{Card, Cards},
    tree::Tree,
};
use crate::{error::WorkError, store::WorkStore};

/// An export with pictures of a few thousand people stays below it.
const LARGEST_FILE: usize = 64 * 1024 * 1024;
/// Others can write between two parts of a long file.
const PEOPLE_AT_ONCE: usize = 200;

/// What an import did. The names and the merges can be taken back one by one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PeopleImport {
    /// Cards with an address, each taken over.
    pub cards: usize,
    /// Addresses that were not known before.
    pub new_addresses: usize,
    /// Those who carry the name of their card now. `People::rename` with an
    /// empty name takes it back.
    pub named: Vec<PersonId>,
    /// Two who were one in the file, in the order of `People::undo_merge`.
    pub joined: Vec<(PersonId, PersonId)>,
    /// Cards that would have joined people with different names from the user.
    pub kept_apart: usize,
    /// Addresses on cards of several people, such as a shared mailbox. They
    /// joined nobody.
    pub shared: usize,
    /// Cards without an address that mail can go to.
    pub without_address: usize,
    /// The file has more cards than Letter reads.
    pub is_cut: bool,
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("the file is larger than {limit} bytes")]
    TooLarge { limit: usize },
    #[error("the file has no vCard")]
    NoCards,
    #[error(transparent)]
    Store(#[from] PortError),
}

impl WorkStore {
    /// Adds the people of a vCard file. The addresses of one card become one
    /// person under its name. A name that the user gave here stays, and so
    /// does everything that mail taught.
    ///
    /// The same file may come again; it changes nothing the second time. That
    /// also completes an import that was interrupted.
    pub fn import_people(&self, file: &[u8]) -> Result<PeopleImport, ImportError> {
        if file.len() > LARGEST_FILE {
            return Err(ImportError::TooLarge {
                limit: LARGEST_FILE,
            });
        }
        let cards = Cards::read(file);
        if cards.with_address.is_empty() && cards.without_address == 0 {
            return Err(ImportError::NoCards);
        }
        let shared = shared_addresses(&cards.with_address);
        let mut report = PeopleImport {
            cards: cards.with_address.len(),
            shared: shared.len(),
            without_address: cards.without_address,
            is_cut: cards.is_cut,
            ..PeopleImport::default()
        };
        for part in people(&cards.with_address, &shared).chunks(PEOPLE_AT_ONCE) {
            report = self.write(|work| {
                let mut import = Import {
                    work,
                    shared: &shared,
                    report: report.clone(),
                };
                part.iter().try_for_each(|cards| import.take(cards))?;
                Ok(import.report)
            })?;
        }
        Ok(report)
    }
}

/// Addresses on cards with different names.
fn shared_addresses(cards: &[Card]) -> HashSet<&str> {
    let mut names: HashMap<&str, &str> = HashMap::new();
    let mut shared = HashSet::new();
    for card in cards {
        for email in &card.emails {
            let name = names.entry(email).or_insert(&card.name);
            if *name != card.name {
                shared.insert(email.as_str());
            }
        }
    }
    shared
}

/// The cards of each person: those that follow from one to the next by an
/// address. They all bear the same name, or the address would be shared. Taken
/// card by card, one person on thousands of cards would take hours.
fn people<'a>(cards: &'a [Card], shared: &HashSet<&str>) -> Vec<Vec<&'a Card>> {
    let mut cards_of: HashMap<&str, Vec<usize>> = HashMap::new();
    for (number, card) in cards.iter().enumerate() {
        for email in own_addresses(card, shared) {
            cards_of.entry(email).or_default().push(number);
        }
    }
    let mut is_taken = vec![false; cards.len()];
    let mut people = Vec::new();
    for first in 0..cards.len() {
        if std::mem::replace(&mut is_taken[first], true) {
            continue;
        }
        let mut person = vec![first];
        let mut at = 0;
        while let Some(card) = person.get(at).map(|number| &cards[*number]) {
            at += 1;
            for email in own_addresses(card, shared) {
                let others = cards_of.remove(email).unwrap_or_default();
                person.extend(
                    others
                        .into_iter()
                        .filter(|number| !std::mem::replace(&mut is_taken[*number], true)),
                );
            }
        }
        people.push(person.into_iter().map(|number| &cards[number]).collect());
    }
    people
}

fn own_addresses<'a>(card: &'a Card, shared: &HashSet<&str>) -> impl Iterator<Item = &'a str> {
    let emails = card.emails.iter().map(String::as_str);
    emails.filter(|email| !shared.contains(email))
}

/// The entries of the user bear different names, so they stay apart.
struct Contradiction;

struct Import<'a> {
    work: &'a Connection,
    shared: &'a HashSet<&'a str>,
    report: PeopleImport,
}

impl Import<'_> {
    fn take(&mut self, cards: &[&Card]) -> Result<(), WorkError> {
        for email in cards.iter().flat_map(|card| &card.emails) {
            self.report.new_addresses += usize::from(Book(self.work).add(email)?);
        }
        if self.take_together(cards)?.is_ok() {
            return Ok(());
        }
        // Some of them may still belong together.
        for card in cards {
            if self.take_together(&[card])?.is_err() {
                self.report.kept_apart += 1;
            }
        }
        Ok(())
    }

    fn take_together(&mut self, cards: &[&Card]) -> Result<Result<(), Contradiction>, WorkError> {
        let tree = Tree(self.work);
        let mut people = Vec::new();
        let mut known = HashSet::new();
        for email in cards
            .iter()
            .flat_map(|card| own_addresses(card, self.shared))
        {
            let entry = tree.entry_of(email)?;
            let entry = entry.ok_or_else(|| WorkError::NotFound(email.to_owned()))?;
            let person = tree.root(entry)?;
            if known.insert(person) {
                people.push(person);
            }
        }
        let person = match self.join(&people)? {
            Ok(person) => person,
            Err(contradiction) => return Ok(Err(contradiction)),
        };
        if let (Some(person), Some(card)) = (person, cards.first()) {
            self.name(person, &card.name)?;
        }
        Ok(Ok(()))
    }

    /// Whoever has a name from the user stands above the others.
    fn join(&mut self, people: &[i64]) -> Result<Result<Option<i64>, Contradiction>, WorkError> {
        let tree = Tree(self.work);
        let mut given = Vec::new();
        for person in people {
            let name = tree.given_name(*person)?.filter(|name| !name.is_empty());
            given.push((*person, name));
        }
        given.sort_by_key(|(_, name)| name.is_none());
        let Some(((into, name), others)) = given.split_first() else {
            return Ok(Ok(None));
        };
        let mut names = others.iter().filter_map(|(_, other)| other.as_ref());
        if names.any(|other| Some(other) != name.as_ref()) {
            return Ok(Err(Contradiction));
        }
        let others: Vec<i64> = others.iter().map(|(other, _)| *other).collect();
        tree.merge_all(*into, &others)?;
        let joined = others
            .iter()
            .map(|other| (PersonId(*into), PersonId(*other)));
        self.report.joined.extend(joined);
        Ok(Ok(Some(*into)))
    }

    fn name(&mut self, person: i64, name: &str) -> Result<(), WorkError> {
        let tree = Tree(self.work);
        if !name.is_empty() && tree.given_name(person)?.is_none() {
            tree.rename(person, name)?;
            self.report.named.push(PersonId(person));
        }
        Ok(())
    }
}
