//! Organisations, and what the user said about them over there.
//!
//! Who is important, may wake the user, or has which page for answers decides
//! what this computer shows and where a button leads. So nothing of it is taken
//! without a word of the user, and all of it is named before.

use letter_attention::{AnswerWay, Organisation, OrganisationId};
use rusqlite::Connection;
use url::Url;

use super::AddedWork;
use crate::{
    error::WorkError,
    infrastructure::organisations::{Organisations, read},
};

/// What the other computer thinks of an organisation and this one does not.
/// Whatever stays as it is here is empty or false.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrganisationAccess {
    /// The domain it is named after here.
    pub id: String,
    /// The name it has over there.
    pub name: String,
    /// They would count as the same organisation.
    pub joined_domains: Vec<String>,
    /// "Marked as important".
    pub is_important: bool,
    /// "May alert in the quiet hours".
    pub may_wake: bool,
    /// Its mail counts as one about servers.
    pub sends_infrastructure: bool,
    /// The page that its button would open.
    pub panel: Option<String>,
    pub answer_way: Option<AnswerWay>,
}

impl OrganisationAccess {
    fn between(there: &Organisation, here: &Organisation, joined_domains: Vec<String>) -> Self {
        let is_unknown =
            here.answer_way == AnswerWay::Unknown && there.answer_way != here.answer_way;
        let panel = there.panel.as_ref().filter(|page| is_web_page(page));
        Self {
            id: here.id.as_str().to_owned(),
            name: there.name.clone(),
            joined_domains,
            is_important: there.is_important && !here.is_important,
            may_wake: there.may_wake && !here.may_wake,
            sends_infrastructure: there.sends_infrastructure && !here.sends_infrastructure,
            panel: panel.filter(|_| here.panel.is_none()).cloned(),
            answer_way: is_unknown.then_some(there.answer_way),
        }
    }

    fn is_empty(&self) -> bool {
        *self
            == Self {
                id: self.id.clone(),
                name: self.name.clone(),
                ..Self::default()
            }
    }

    fn apply(&self, organisations: &Organisations<'_>) -> Result<(), WorkError> {
        for domain in &self.joined_domains {
            organisations.join(&OrganisationId::new(&self.id), domain)?;
        }
        // Read again: a domain that joined may have brought something.
        let Some(mut here) = organisations.of_domain(&self.id)? else {
            return Ok(());
        };
        here.is_important |= self.is_important;
        here.may_wake |= self.may_wake;
        here.sends_infrastructure |= self.sends_infrastructure;
        here.panel = here.panel.or_else(|| self.panel.clone());
        if let Some(way) = self
            .answer_way
            .filter(|_| here.answer_way == AnswerWay::Unknown)
        {
            here.answer_way = way;
        }
        organisations.save(&here)
    }
}

/// The page of a button; a browser would also open files and programs.
fn is_web_page(page: &str) -> bool {
    Url::parse(page).is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.has_host())
}

/// Before everything else, for they say to whom mail belongs. New ones come
/// under their name. Returns what is only allowed with the consent of the user;
/// with it, it is done already.
pub(super) fn merge_organisations(
    work: &Connection,
    has_consent: bool,
    added: &mut AddedWork,
) -> Result<Vec<OrganisationAccess>, WorkError> {
    let organisations = Organisations(work);
    let mut asked = Vec::new();
    for there in all_there(work)? {
        if organisations.of_domain(there.id.as_str())?.is_none() {
            organisations.join(&there.id, there.id.as_str())?;
            work.prepare_cached("UPDATE main.organisations SET name = ?2 WHERE id = ?1")?
                .execute([there.id.as_str(), &there.name])?;
            added.organisations += 1;
        }
        let Some(here) = organisations.of_domain(there.id.as_str())? else {
            continue;
        };
        let mut domains = standing_alone(work, there.id.as_str())?;
        domains.retain(|domain| domain != here.id.as_str());
        let access = OrganisationAccess::between(&there, &here, domains);
        if access.is_empty() {
            continue;
        }
        if has_consent {
            access.apply(&organisations)?;
        }
        asked.push(access);
    }
    Ok(asked)
}

fn all_there(work: &Connection) -> Result<Vec<Organisation>, WorkError> {
    let mut statement = work.prepare(
        "SELECT id, name, is_important, may_wake, sends_infrastructure, panel, answer_way
         FROM stage.organisations ORDER BY id",
    )?;
    let organisations = statement.query_map([], read)?;
    Ok(organisations.collect::<Result<_, _>>()?)
}

/// The domains of an organisation over there that the user joined with nothing
/// here.
fn standing_alone(work: &Connection, id: &str) -> Result<Vec<String>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT domain FROM stage.organisation_domains s WHERE organisation = ?1
             AND NOT EXISTS (SELECT 1 FROM main.organisation_domains m
                 WHERE m.domain = s.domain AND (m.organisation <> m.domain
                     OR 1 < (SELECT COUNT(*) FROM main.organisation_domains o
                             WHERE o.organisation = m.organisation)))
         ORDER BY domain",
    )?;
    let domains = statement.query_map([id], |row| row.get(0))?;
    Ok(domains.collect::<Result<_, _>>()?)
}
