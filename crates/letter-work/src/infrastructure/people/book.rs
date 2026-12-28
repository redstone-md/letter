//! What mail says about addresses, and their completion.

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{AccountId, Address};
use letter_mail::{Correspondence, PersonId, Suggestion};
use rusqlite::{Connection, ToSql, params, params_from_iter};

use super::{
    search::Wanted,
    tree::{Tree, key},
};
use crate::{
    error::WorkError,
    infrastructure::columns::{Columns, Time},
};

/// Clocks differ, but mail from next year would stay on top until then.
const FUTURE: TimeDelta = TimeDelta::days(1);
const LONGEST_NAME: usize = 120;

pub(super) struct Book<'a>(pub &'a Connection);

impl Book<'_> {
    /// Keeps the latest moment and the name of that moment, so the order in
    /// which mail is read does not matter.
    pub fn learn(
        &self,
        letter: &Correspondence<'_>,
        other: &Address,
        now: DateTime<Utc>,
    ) -> Result<(), WorkError> {
        if letter.at > now + FUTURE {
            return Ok(());
        }
        let email = key(&other.email);
        self.add(&email)?;
        if letter.is_outgoing {
            self.0
                .prepare_cached(
                    "INSERT INTO address_uses(email, account, written_at) VALUES(?1, ?2, ?3)
                     ON CONFLICT(email, account) DO UPDATE SET written_at = excluded.written_at
                     WHERE excluded.written_at > written_at",
                )?
                .execute(params![email, letter.account.as_str(), Time(letter.at)])?;
        } else {
            self.0
                .prepare_cached(
                    "UPDATE person_addresses SET heard_at = ?2
                     WHERE email = ?1 AND (heard_at IS NULL OR heard_at < ?2)",
                )?
                .execute(params![email, Time(letter.at)])?;
        }
        let name = tidy(&other.name);
        if name.is_empty() {
            return Ok(());
        }
        // Of two names from one moment the greater wins, whichever came first.
        let is_same: bool = self
            .0
            .prepare_cached("SELECT name = ?2 FROM person_addresses WHERE email = ?1")?
            .query_row([&email, &name], |row| row.get(0))?;
        let changed = self
            .0
            .prepare_cached(
                "UPDATE person_addresses SET name = ?2, name_from = ?3
                 WHERE email = ?1 AND (name_from IS NULL OR (name_from, name) < (?3, ?2))",
            )?
            .execute(params![email, name, Time(letter.at)])?;
        if changed > 0 && !is_same {
            Tree(self.0).index_person_of(&email)?;
        }
        Ok(())
    }

    /// Also an address that is not known yet: old mail may still bring it.
    pub fn forget(&self, address: &Address, now: DateTime<Utc>) -> Result<(), WorkError> {
        let email = key(&address.email);
        self.add(&email)?;
        self.0.execute(
            "UPDATE person_addresses SET forgotten_at = ?2 WHERE email = ?1",
            params![email, Time(now)],
        )?;
        Ok(())
    }

    pub fn complete(
        &self,
        wanted: &Wanted,
        account: &AccountId,
        limit: usize,
    ) -> Result<Vec<Suggestion>, WorkError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut values: Vec<&dyn ToSql> = Vec::new();
        let account = account.as_str();
        values.push(&account);
        values.push(&limit);
        let mut matches = Vec::new();
        for word in &wanted.words {
            let ways: Vec<String> = word
                .iter()
                .map(|way| {
                    values.push(way);
                    format!("instr(search, ?{}) > 0", values.len())
                })
                .collect();
            matches.push(format!("({})", ways.join(" OR ")));
        }
        let mut statement = self.0.prepare_cached(&format!(
            "SELECT email, person, here, anywhere FROM (
                 SELECT email, person, heard_at, forgotten_at,
                     (SELECT written_at FROM address_uses AS uses
                      WHERE uses.email = found.email AND account = ?1) AS here,
                     (SELECT MAX(written_at) FROM address_uses AS uses
                      WHERE uses.email = found.email) AS anywhere
                 FROM person_addresses AS found WHERE {})
             WHERE forgotten_at IS NULL OR anywhere > forgotten_at
             ORDER BY here DESC, anywhere DESC, heard_at DESC, email LIMIT ?2",
            matches.join(" AND ")
        ))?;
        let mut rows = statement.query(params_from_iter(values))?;
        let mut suggestions = Vec::new();
        while let Some(row) = rows.next()? {
            let email: String = row.get("email")?;
            let person = Tree(self.0).root(row.get("person")?)?;
            suggestions.push(Suggestion {
                person: PersonId(person),
                address: Address::new(Tree(self.0).name(person)?, email),
                written_at: row.optional_time("here")?,
            });
        }
        Ok(suggestions)
    }

    /// Every address begins as a person of its own.
    fn add(&self, email: &str) -> Result<(), WorkError> {
        let tree = Tree(self.0);
        if tree.entry_of(email)?.is_some() {
            return Ok(());
        }
        let entry = tree.new_entry()?;
        self.0
            .prepare_cached(
                "INSERT INTO person_addresses(email, person, name, search)
                 VALUES(?1, ?2, '', '')",
            )?
            .execute(params![email, entry])?;
        tree.index(entry)
    }
}

/// A name from a header, as it may stand beside an address. One that holds an
/// address itself says nothing, or pretends to be somebody else.
pub(super) fn tidy(name: &str) -> String {
    if name.contains('@') {
        return String::new();
    }
    let visible: String = name
        .chars()
        .take(LONGEST_NAME)
        .filter(|c| c.is_whitespace() || !(c.is_control() || is_direction(*c)))
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    words.join(" ").trim_matches(['"', '\'', ' ']).to_owned()
}

/// Invisible marks that turn the text around them.
fn is_direction(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
