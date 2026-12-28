//! Parties and addresses by number, and which domains belong together.

use letter_attention::Party;
use rusqlite::{Connection, OptionalExtension};

use super::columns::{Json, PartyName};
use crate::error::WorkError;

pub(super) struct Names<'a>(pub &'a Connection);

impl Names<'_> {
    pub fn find(&self, name: &str) -> Result<Option<i64>, WorkError> {
        Ok(self
            .0
            .prepare_cached("SELECT id FROM names WHERE name = ?1")?
            .query_row([name], |row| row.get(0))
            .optional()?)
    }

    pub fn find_or_add(&self, name: &str) -> Result<i64, WorkError> {
        if let Some(id) = self.find(name)? {
            return Ok(id);
        }
        self.0
            .prepare_cached("INSERT INTO names(name) VALUES(?1)")?
            .execute([name])?;
        Ok(self.0.last_insert_rowid())
    }

    /// The name of the organisation a party belongs to after domains were
    /// joined, or its own.
    pub fn owner(&self, party: &Party) -> Result<String, WorkError> {
        let Party::Organisation(id) = party else {
            return Ok(PartyName::text(party));
        };
        let owner: Option<String> = self
            .0
            .prepare_cached("SELECT organisation FROM organisation_domains WHERE domain = ?1")?
            .query_row([id.as_str()], |row| row.get(0))
            .optional()?;
        let owner = owner.as_deref().unwrap_or(id.as_str());
        Ok(PartyName::organisation(owner))
    }

    /// Every name a party has had, as a JSON list for `json_each`.
    pub fn all_of(&self, party: &Party) -> Result<Json<Vec<String>>, WorkError> {
        let owner = self.owner(party)?;
        let mut names = vec![owner.clone()];
        if let Some(id) = owner.strip_prefix("o:") {
            let mut statement = self.0.prepare_cached(
                "SELECT domain FROM organisation_domains WHERE organisation = ?1",
            )?;
            for domain in statement.query_map([id], |row| row.get::<_, String>(0))? {
                names.push(PartyName::organisation(&domain?));
            }
        }
        names.push(PartyName::text(party));
        names.sort_unstable();
        names.dedup();
        Ok(Json(names))
    }
}
