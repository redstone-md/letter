//! Who belongs together. Every address keeps an entry of its own; a merge puts
//! one entry under another, and the topmost entry is the person.

use letter_core::AccountId;
use letter_mail::{Person, PersonAddress, PersonId};
use rusqlite::{Connection, OptionalExtension, params};

use super::{book::visible, search::searchable};
use crate::{
    error::WorkError,
    infrastructure::columns::{Columns, Time},
};

/// The entries of a person, `?1` being the topmost.
const MEMBERS: &str = "WITH RECURSIVE members(id, depth) AS (
    SELECT ?1, 0 UNION ALL
    SELECT people.id, depth + 1 FROM people JOIN members ON merged_into = members.id)";

pub(in crate::infrastructure) struct Tree<'a>(pub &'a Connection);

/// The form in which an address is stored.
pub(super) fn key(email: &str) -> String {
    email.trim().to_lowercase()
}

impl Tree<'_> {
    pub fn entry_of(&self, email: &str) -> Result<Option<i64>, WorkError> {
        Ok(self
            .0
            .prepare_cached("SELECT person FROM person_addresses WHERE email = ?1")?
            .query_row([key(email)], |row| row.get(0))
            .optional()?)
    }

    pub fn new_entry(&self) -> Result<i64, WorkError> {
        self.0
            .prepare_cached("INSERT INTO people(name) VALUES(NULL)")?
            .execute([])?;
        Ok(self.0.last_insert_rowid())
    }

    /// The topmost entry: the person.
    pub fn root(&self, entry: i64) -> Result<i64, WorkError> {
        let mut statement = self
            .0
            .prepare_cached("SELECT merged_into FROM people WHERE id = ?1")?;
        let mut top = entry;
        loop {
            let above: Option<Option<i64>> =
                statement.query_row([top], |row| row.get(0)).optional()?;
            match above {
                Some(Some(above)) => top = above,
                Some(None) => return Ok(top),
                None => return Err(WorkError::NotFound(format!("person {top}"))),
            }
        }
    }

    /// The name of a person, given its topmost entry; empty when none is known.
    /// What the user said counts first, and whoever stands higher.
    pub fn name(&self, root: i64) -> Result<String, WorkError> {
        if let Some(given) = self.given_name(root)?.filter(|name| !name.is_empty()) {
            return Ok(given);
        }
        let name = self
            .0
            .prepare_cached(&format!(
                "{MEMBERS}
                 SELECT name FROM members JOIN person_addresses ON person = members.id
                 WHERE name <> '' ORDER BY depth, name_from DESC, email LIMIT 1"
            ))?
            .query_row([root], |row| row.get(0))
            .optional()?;
        Ok(name.unwrap_or_default())
    }

    /// Empty when the user left the choice to the mail.
    pub fn given_name(&self, root: i64) -> Result<Option<String>, WorkError> {
        Ok(self
            .0
            .prepare_cached(&format!(
                "{MEMBERS}
                 SELECT name FROM members JOIN people USING(id)
                 WHERE name IS NOT NULL ORDER BY depth, name = '', id LIMIT 1"
            ))?
            .query_row([root], |row| row.get(0))
            .optional()?)
    }

    /// `None` as well for an entry whose addresses were all separated.
    pub fn person(&self, entry: i64) -> Result<Option<Person>, WorkError> {
        let root = match self.root(entry) {
            Err(WorkError::NotFound(_)) => return Ok(None),
            root => root?,
        };
        let mut addresses = Vec::new();
        for email in self.emails(root)? {
            addresses.push(self.address(email)?);
        }
        let last_use = |address: &PersonAddress| {
            let written = address.written_at.iter().map(|(_, at)| *at);
            written.chain(address.heard_at).max()
        };
        addresses.sort_by_key(|address| std::cmp::Reverse(last_use(address)));
        let Some(first) = addresses.first() else {
            return Ok(None);
        };
        let mut name = self.name(root)?;
        if name.is_empty() {
            name.clone_from(&first.email);
        }
        Ok(Some(Person {
            id: PersonId(root),
            name,
            addresses,
        }))
    }

    pub fn rename(&self, entry: i64, name: &str) -> Result<(), WorkError> {
        let root = self.root(entry)?;
        let name = visible(name);
        self.0
            .prepare_cached("UPDATE people SET name = NULLIF(?2, '') WHERE id = ?1")?
            .execute(params![root, name])?;
        if name.is_empty() && self.given_name(root)?.is_some() {
            // Else the name of somebody merged into this person would come up.
            self.0
                .execute("UPDATE people SET name = '' WHERE id = ?1", [root])?;
        }
        self.index(root)
    }

    pub fn merge(&self, into: i64, other: i64) -> Result<(), WorkError> {
        self.merge_all(into, &[other])
    }

    /// The index names every address of a person, so it is written once for all.
    pub fn merge_all(&self, into: i64, others: &[i64]) -> Result<(), WorkError> {
        let root = self.root(into)?;
        let mut has_grown = false;
        for other in others {
            let joined = self.root(*other)?;
            if root != joined {
                self.0
                    .prepare_cached(
                        "UPDATE people SET merged_into = ?2, asked_into = ?3, asked_other = ?4
                         WHERE id = ?1",
                    )?
                    .execute([joined, root, into, *other])?;
                has_grown = true;
            }
        }
        if has_grown {
            self.index(root)?;
        }
        Ok(())
    }

    /// Finds the merge by what was asked for: after others were undone, the
    /// two may stand somewhere else.
    pub fn undo_merge(&self, into: i64, other: i64) -> Result<(), WorkError> {
        let joined = self
            .0
            .query_row(
                "SELECT id FROM people
                 WHERE merged_into IS NOT NULL AND asked_into = ?1 AND asked_other = ?2
                 ORDER BY id = ?2 DESC LIMIT 1",
                [into, other],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(joined) = joined {
            let root = self.root(joined)?;
            self.take_out(joined)?;
            self.index(joined)?;
            self.index(root)?;
        }
        Ok(())
    }

    pub fn separate(&self, email: &str) -> Result<i64, WorkError> {
        let entry = self
            .entry_of(email)?
            .ok_or_else(|| WorkError::NotFound(key(email)))?;
        let root = self.root(entry)?;
        if self.emails(root)?.len() <= 1 {
            return Ok(root);
        }
        let has_others_below: bool = self
            .0
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM people WHERE merged_into = ?1)")?
            .query_row([entry], |row| row.get(0))?;
        let own = if has_others_below {
            // The entry goes on holding the others together.
            let own = self.new_entry()?;
            self.0.execute(
                "UPDATE person_addresses SET person = ?2 WHERE email = ?1",
                params![key(email), own],
            )?;
            own
        } else {
            self.take_out(entry)?;
            entry
        };
        self.index(own)?;
        self.index(root)?;
        Ok(own)
    }

    /// Writes down what the completion finds the addresses of a person by.
    pub fn index(&self, root: i64) -> Result<(), WorkError> {
        let name = self.name(root)?;
        for email in self.emails(root)? {
            let own: String = self
                .0
                .prepare_cached("SELECT name FROM person_addresses WHERE email = ?1")?
                .query_row([&email], |row| row.get(0))?;
            self.0
                .prepare_cached("UPDATE person_addresses SET search = ?2 WHERE email = ?1")?
                .execute([&email, &searchable(&[&name, &own], &email)])?;
        }
        Ok(())
    }

    /// Makes an entry the top of its own again, with those below it.
    fn take_out(&self, entry: i64) -> Result<(), WorkError> {
        self.0
            .prepare_cached(
                "UPDATE people SET merged_into = NULL, asked_into = NULL, asked_other = NULL
                 WHERE id = ?1",
            )?
            .execute([entry])?;
        Ok(())
    }

    fn emails(&self, root: i64) -> Result<Vec<String>, WorkError> {
        let mut statement = self.0.prepare_cached(&format!(
            "{MEMBERS}
             SELECT email FROM person_addresses JOIN members ON person = members.id
             ORDER BY depth, email"
        ))?;
        let emails = statement.query_map([root], |row| row.get(0))?;
        Ok(emails.collect::<Result<_, _>>()?)
    }

    fn address(&self, email: String) -> Result<PersonAddress, WorkError> {
        let heard_at = self
            .0
            .prepare_cached("SELECT heard_at FROM person_addresses WHERE email = ?1")?
            .query_row([&email], |row| row.optional_time("heard_at"))?;
        let mut statement = self.0.prepare_cached(
            "SELECT account, written_at FROM address_uses WHERE email = ?1
             ORDER BY written_at DESC, account",
        )?;
        let written_at = statement
            .query_map([&email], |row| {
                let account: String = row.get("account")?;
                let Time(at) = row.get("written_at")?;
                Ok((AccountId::from_address(&account), at))
            })?
            .collect::<Result<_, _>>()?;
        Ok(PersonAddress {
            email,
            heard_at,
            written_at,
        })
    }
}
