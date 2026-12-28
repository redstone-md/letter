//! From a decision back to the messages it is about.

use letter_attention::{MessageKey, OrganisationId, Party, Target, TextKey};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use super::{
    columns::{Columns, Json, PartyName},
    names::Names,
};
use crate::error::WorkError;

pub(super) struct Reach<'a>(pub &'a Connection);

/// A message and its place in the order, the newest first.
type Placed = (i64, i64, MessageKey);

impl Reach<'_> {
    /// The next messages after the one that ended the last page.
    pub fn messages(
        &self,
        target: &Target,
        after: Option<&MessageKey>,
        limit: usize,
    ) -> Result<Option<Vec<MessageKey>>, WorkError> {
        let from = after.map_or(Ok((i64::MAX, i64::MAX)), |key| self.place_of(key))?;
        let names = Names(self.0);
        let mut found = match target {
            Target::Text(keys) => self.with_texts(keys, from, limit)?,
            Target::Sender(address) => {
                let id = names.find(&PartyName::address(address))?;
                self.with_names("address", &Vec::from_iter(id), from, limit)?
            }
            Target::Domain(domain) => {
                let ids = self.addresses_at(OrganisationId::new(domain).as_str())?;
                self.with_names("address", &ids, from, limit)?
            }
            Target::Organisation(id) => {
                let id = names.find(&names.owner(&Party::Organisation(id.clone()))?)?;
                self.with_names("party", &Vec::from_iter(id), from, limit)?
            }
            Target::Case(case) => self.pages(
                "SELECT o.at, o.id, o.message FROM case_messages c
                 JOIN observations o ON o.message = c.message
                 WHERE c.case_id = ?1 AND (o.at, o.id) < (?2, ?3)
                 ORDER BY o.at DESC, o.id DESC LIMIT ?4",
                params![case.0, from.0, from.1, rows(limit)],
            )?,
            Target::Mail(key) => {
                let is_first = after.is_none() && limit > 0;
                return Ok(Some(is_first.then(|| key.clone()).into_iter().collect()));
            }
            Target::Newsletter(_) | Target::Object(_) => return Ok(None),
        };
        found.sort_unstable_by(|one, other| other.cmp(one));
        // One mail may carry two of the texts.
        found.dedup();
        found.truncate(limit);
        Ok(Some(found.into_iter().map(|(_, _, key)| key).collect()))
    }

    fn place_of(&self, key: &MessageKey) -> Result<(i64, i64), WorkError> {
        self.0
            .prepare_cached("SELECT at, id FROM observations WHERE message = ?1")?
            .query_row([key.to_string()], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?
            .ok_or_else(|| WorkError::NotFound(format!("message {key}")))
    }

    fn with_texts(
        &self,
        keys: &[TextKey],
        from: (i64, i64),
        limit: usize,
    ) -> Result<Vec<Placed>, WorkError> {
        let mut found = Vec::new();
        for key in keys {
            found.extend(self.pages(
                "SELECT t.at, o.id, o.message FROM observed_texts t
                 JOIN observations o ON o.id = t.observation
                 WHERE t.text = (SELECT id FROM texts WHERE key = ?1)
                     AND (t.at, t.observation) < (?2, ?3)
                 ORDER BY t.at DESC, t.observation DESC LIMIT ?4",
                params![key.0, from.0, from.1, rows(limit)],
            )?);
        }
        Ok(found)
    }

    /// Asked for each name and for proven and other mail by itself, so that the
    /// index gives the order and only a page is read.
    fn with_names(
        &self,
        column: &str,
        ids: &[i64],
        from: (i64, i64),
        limit: usize,
    ) -> Result<Vec<Placed>, WorkError> {
        let query = format!(
            "SELECT at, id, message FROM observations
             WHERE {column} = ?1 AND is_proven = ?2 AND at <= ?3 AND (at, id) < (?3, ?4)
             ORDER BY at DESC, id DESC LIMIT ?5"
        );
        let mut found = Vec::new();
        for id in ids {
            for is_proven in [false, true] {
                let asked = params![id, is_proven, from.0, from.1, rows(limit)];
                found.extend(self.pages(&query, asked)?);
            }
        }
        Ok(found)
    }

    /// Every address of a domain and of the names below it.
    fn addresses_at(&self, domain: &str) -> Result<Vec<i64>, WorkError> {
        let endings = Json([format!("@{domain}"), format!(".{domain}")]);
        let mut statement = self.0.prepare_cached(
            "SELECT id FROM names WHERE name LIKE 'p:%' AND EXISTS (
                 SELECT 1 FROM json_each(?1) WHERE substr(name, -length(value)) = value)",
        )?;
        let ids = statement.query_map([endings], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    fn pages(&self, query: &str, asked: impl Params) -> Result<Vec<Placed>, WorkError> {
        let mut statement = self.0.prepare_cached(query)?;
        let found = statement.query_map(asked, |row: &Row<'_>| {
            Ok((row.get(0)?, row.get(1)?, row.key("message")?))
        })?;
        Ok(found.collect::<Result<_, _>>()?)
    }
}

fn rows(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}
