//! The address book: `People`.

mod book;
mod cards;
pub(crate) mod import;
mod search;
mod spelling;
pub(super) mod tree;

use chrono::Utc;
use letter_core::{AccountId, Address, PortError};
use letter_mail::{Correspondence, People, Person, PersonId, Suggestion};

use self::{book::Book, search::Wanted, tree::Tree};
use crate::store::WorkStore;

impl People for WorkStore {
    fn learn(&self, letter: &Correspondence<'_>) -> Result<(), PortError> {
        let others = letter.others();
        if others.is_empty() {
            return Ok(());
        }
        self.write(|work| {
            others
                .iter()
                .try_for_each(|other| Book(work).learn(letter, other, Utc::now()))
        })
    }

    fn complete(
        &self,
        typed: &str,
        account: &AccountId,
        limit: usize,
    ) -> Result<Vec<Suggestion>, PortError> {
        let Some(wanted) = Wanted::typed(typed) else {
            return Ok(Vec::new());
        };
        self.read(|work| Book(work).complete(&wanted, account, limit))
    }

    fn person(&self, id: PersonId) -> Result<Option<Person>, PortError> {
        self.read(|work| Tree(work).person(id.0))
    }

    fn person_of(&self, email: &str) -> Result<Option<Person>, PortError> {
        self.read(|work| {
            let tree = Tree(work);
            match tree.entry_of(email)? {
                Some(entry) => tree.person(entry),
                None => Ok(None),
            }
        })
    }

    fn rename(&self, id: PersonId, name: &str) -> Result<(), PortError> {
        self.write(|work| Tree(work).rename(id.0, name))
    }

    fn merge(&self, into: PersonId, other: PersonId) -> Result<(), PortError> {
        self.write(|work| Tree(work).merge(into.0, other.0))
    }

    fn undo_merge(&self, into: PersonId, other: PersonId) -> Result<(), PortError> {
        self.write(|work| Tree(work).undo_merge(into.0, other.0))
    }

    fn separate(&self, email: &str) -> Result<PersonId, PortError> {
        self.write(|work| Tree(work).separate(email).map(PersonId))
    }

    fn forget(&self, address: &Address) -> Result<(), PortError> {
        self.write(|work| Book(work).forget(address, Utc::now()))
    }

    fn remember(&self, address: &Address) -> Result<(), PortError> {
        self.write(|work| Book(work).remember(address))
    }
}
