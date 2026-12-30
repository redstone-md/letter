//! Organisations and own objects of `Ledger`.

use letter_attention::{AnswerWay, Organisation, OrganisationId, OwnObject, Party};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{
    columns::{Columns, PartyName, Word},
    names::Names,
};
use crate::error::WorkError;

const SELECT: &str = "SELECT id, name, is_important, may_wake, sends_infrastructure, panel,
    answer_way FROM organisations";

pub(super) struct Organisations<'a>(pub &'a Connection);

impl Organisations<'_> {
    pub fn of_domain(&self, domain: &str) -> Result<Option<Organisation>, WorkError> {
        let domain = OrganisationId::new(domain);
        self.0
            .prepare_cached(&format!(
                "{SELECT} WHERE id =
                 (SELECT organisation FROM organisation_domains WHERE domain = ?1)"
            ))?
            .query_row([domain.as_str()], read)
            .optional()?
            .map(|found| self.with_domains(found))
            .transpose()
    }

    pub fn all(&self) -> Result<Vec<Organisation>, WorkError> {
        self.0
            .prepare_cached(&format!("{SELECT} ORDER BY name, id"))?
            .query_map([], read)?
            .map(|found| self.with_domains(found?))
            .collect()
    }

    pub fn save(&self, organisation: &Organisation) -> Result<(), WorkError> {
        let id = organisation.id.as_str();
        // Whether it ever wrote about servers comes from its mail, so an older
        // value in the hands of a caller does not take it back.
        self.0
            .prepare_cached(
                "INSERT INTO organisations(id, name, is_important, may_wake,
                     sends_infrastructure, panel, answer_way)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name,
                     is_important = excluded.is_important, may_wake = excluded.may_wake,
                     sends_infrastructure =
                         MAX(sends_infrastructure, excluded.sends_infrastructure),
                     panel = excluded.panel, answer_way = excluded.answer_way",
            )?
            .execute(params![
                id,
                organisation.name,
                organisation.is_important,
                organisation.may_wake,
                organisation.sends_infrastructure,
                organisation.panel,
                Word(organisation.answer_way),
            ])?;
        let mut wanted: Vec<OrganisationId> = organisation
            .domains
            .iter()
            .map(|domain| OrganisationId::new(domain))
            .collect();
        wanted.push(organisation.id.clone());
        for domain in self.domains(id)? {
            if !wanted.contains(&OrganisationId::new(&domain)) {
                self.leave(&domain)?;
            }
        }
        for domain in &wanted {
            self.assign(id, domain.as_str())?;
        }
        Ok(())
    }

    /// Joins a domain. When the domain was an organisation of its own, that one
    /// is taken in with everything the user said about it.
    pub fn join(&self, organisation: &OrganisationId, domain: &str) -> Result<(), WorkError> {
        // The organisation may itself have been taken in by another one.
        let owner = Names(self.0).owner(&Party::Organisation(organisation.clone()))?;
        let owner = owner.trim_start_matches("o:");
        self.add(owner)?;
        self.assign(owner, OrganisationId::new(domain).as_str())
    }

    /// Notes that an organisation writes about servers, domains or network.
    pub fn sends_infrastructure(&self, id: &str) -> Result<(), WorkError> {
        self.add(id)?;
        self.0
            .prepare_cached(
                "UPDATE organisations SET sends_infrastructure = 1
                 WHERE id = ?1 AND sends_infrastructure = 0",
            )?
            .execute([id])?;
        Ok(())
    }

    pub fn own_objects(&self) -> Result<Vec<OwnObject>, WorkError> {
        let mut statement = self
            .0
            .prepare_cached("SELECT kind, value FROM objects ORDER BY id")?;
        let objects = statement.query_map([], read_object)?;
        Ok(objects.collect::<Result<_, _>>()?)
    }

    pub fn save_own_object(&self, object: &OwnObject) -> Result<(), WorkError> {
        self.0.execute(
            "INSERT INTO objects(kind, value) VALUES(?1, ?2)
             ON CONFLICT(kind, value) DO UPDATE SET value = excluded.value",
            params![Word(object.kind), object.value.trim()],
        )?;
        Ok(())
    }

    pub fn remove_own_object(&self, object: &OwnObject) -> Result<(), WorkError> {
        self.0.execute(
            "DELETE FROM objects WHERE kind = ?1 AND value = ?2",
            params![Word(object.kind), object.value.trim()],
        )?;
        Ok(())
    }

    fn add(&self, id: &str) -> Result<(), WorkError> {
        let added = self
            .0
            .prepare_cached(
                "INSERT INTO organisations(id, name, answer_way) VALUES(?1, ?1, ?2)
                 ON CONFLICT(id) DO NOTHING",
            )?
            .execute(params![id, Word(AnswerWay::Unknown)])?;
        if added > 0 {
            self.assign(id, id)?;
        }
        Ok(())
    }

    fn assign(&self, id: &str, domain: &str) -> Result<(), WorkError> {
        let former: Option<String> = self
            .0
            .query_row(
                "SELECT organisation FROM organisation_domains WHERE domain = ?1",
                [domain],
                |row| row.get(0),
            )
            .optional()?;
        if former.as_deref() == Some(id) {
            return Ok(());
        }
        let mut domains = vec![domain.to_owned()];
        if domain != id && former.as_deref() == Some(domain) {
            domains.extend(self.domains(domain)?);
            self.0.execute(
                "UPDATE organisations SET
                     is_important = MAX(organisations.is_important, other.is_important),
                     may_wake = MAX(organisations.may_wake, other.may_wake),
                     sends_infrastructure =
                         MAX(organisations.sends_infrastructure, other.sends_infrastructure),
                     panel = COALESCE(organisations.panel, other.panel),
                     answer_way = CASE organisations.answer_way WHEN ?3
                         THEN other.answer_way ELSE organisations.answer_way END
                 FROM (SELECT * FROM organisations WHERE id = ?2) AS other
                 WHERE organisations.id = ?1",
                params![id, domain, Word(AnswerWay::Unknown)],
            )?;
        }
        for domain in &domains {
            self.0.execute(
                "INSERT INTO organisation_domains(domain, organisation) VALUES(?1, ?2)
                 ON CONFLICT(domain) DO UPDATE SET organisation = excluded.organisation",
                [domain.as_str(), id],
            )?;
            self.move_history(domain, id)?;
        }
        if domain != id {
            self.0
                .execute("DELETE FROM organisations WHERE id = ?1", [domain])?;
        }
        Ok(())
    }

    /// The domain stands alone again.
    fn leave(&self, domain: &str) -> Result<(), WorkError> {
        self.0.execute(
            "DELETE FROM organisation_domains WHERE domain = ?1",
            [domain],
        )?;
        self.move_history(domain, domain)
    }

    /// Counts the mail of a domain for another organisation from now on.
    fn move_history(&self, domain: &str, organisation: &str) -> Result<(), WorkError> {
        let names = Names(self.0);
        let Some(origin) = names.find(&PartyName::organisation(domain))? else {
            return Ok(());
        };
        let party = names.find_or_add(&PartyName::organisation(organisation))?;
        for table in ["observations", "texts"] {
            self.0.execute(
                &format!("UPDATE {table} SET party = ?1 WHERE origin = ?2 AND party <> ?1"),
                [party, origin],
            )?;
        }
        Ok(())
    }

    fn domains(&self, id: &str) -> Result<Vec<String>, WorkError> {
        // The first domain is the one the organisation is named after.
        let mut statement = self.0.prepare_cached(
            "SELECT domain FROM organisation_domains WHERE organisation = ?1
             ORDER BY domain <> ?1, domain",
        )?;
        let domains = statement.query_map([id], |row| row.get(0))?;
        Ok(domains.collect::<Result<_, _>>()?)
    }

    fn with_domains(&self, mut organisation: Organisation) -> Result<Organisation, WorkError> {
        organisation.domains = self.domains(organisation.id.as_str())?;
        Ok(organisation)
    }
}

/// Without its domains.
pub(super) fn read(row: &Row<'_>) -> rusqlite::Result<Organisation> {
    Ok(Organisation {
        id: OrganisationId::new(&row.get::<_, String>("id")?),
        name: row.get("name")?,
        domains: Vec::new(),
        is_important: row.get("is_important")?,
        may_wake: row.get("may_wake")?,
        sends_infrastructure: row.get("sends_infrastructure")?,
        panel: row.get("panel")?,
        answer_way: row.word("answer_way")?,
    })
}

pub(super) fn read_object(row: &Row<'_>) -> rusqlite::Result<OwnObject> {
    Ok(OwnObject {
        kind: row.word("kind")?,
        value: row.get("value")?,
    })
}
