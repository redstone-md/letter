//! What a query means for the tables.

use chrono::{Local, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use letter_core::fold;
use rusqlite::Connection;

use super::{
    expression::{self, Columns, Term},
    index::{account_mark, account_number, content_mark},
};
use crate::{
    domain::query::{Chip, Content, SearchQuery, SearchedFolder, Trait},
    infrastructure::storage::{
        ids::first_at,
        rows::{kind_code, mark_bit, role_code},
    },
};

/// Copies in drafts (2) and trash (5) and what the user wrote have no place.
const HAS_PLACE: &str = "m.outgoing = 0 AND m.role NOT IN (2, 5)";
/// A draft (2) is no answer yet, and in spam (4) and trash (5) stand discarded
/// drafts and mail that only claims to be from the user. The list of threads
/// comes first because it is built once.
const ANSWERED: &str = "m.outgoing = 0 AND m.thread IN (
    SELECT o.thread FROM messages o INDEXED BY messages_own_by_thread
    WHERE o.outgoing = 1 AND o.role NOT IN (2, 4, 5)
) AND EXISTS (
    SELECT 1 FROM messages o INDEXED BY messages_own_by_thread
    WHERE o.thread = m.thread AND o.outgoing = 1 AND o.role NOT IN (2, 4, 5) AND o.id > m.id)";
const NEVER: &str = "0";

/// Words of the people columns that belong to one chip.
#[derive(Debug, Clone)]
pub(super) struct PersonTerms {
    pub columns: Columns,
    pub terms: Vec<Term>,
}

/// A query, resolved against the accounts and folders that are here.
#[derive(Debug, Clone)]
pub(super) struct Plan {
    pub words: Vec<Term>,
    pub people: Vec<PersonTerms>,
    /// Parts for both indexes that no spelling changes.
    fixed: Vec<String>,
    /// A number that may stand in any text is asked for.
    has_number: bool,
    /// Limits of `messages m`. They hold numbers of this module only.
    limits: Vec<String>,
    /// Ids, which follow the date: from the first, below the second.
    pub range: (i64, i64),
}

impl Plan {
    pub fn new(connection: &Connection, query: &SearchQuery) -> rusqlite::Result<Self> {
        let mut plan = Self {
            words: query
                .words
                .iter()
                .filter_map(|word| Term::new(word))
                .collect(),
            people: Vec::new(),
            fixed: Vec::new(),
            has_number: false,
            limits: Vec::new(),
            range: (i64::MIN, i64::MAX),
        };
        let mut accounts = Vec::new();
        let mut one_of = Alternatives::default();
        for chip in &query.chips {
            match chip {
                Chip::From(name) => plan.add_person(Columns::Sender, name),
                Chip::To(name) => plan.add_person(Columns::Recipients, name),
                Chip::Person(name) => plan.add_person(Columns::People, name),
                // One that was never read has no number, and no mail either.
                Chip::Account(account) => accounts.push(account_mark(
                    account_number(connection, account)?.unwrap_or(0),
                )),
                Chip::Type(kind) => one_of.kinds.push(kind_code(*kind).to_string()),
                Chip::Place(place) => one_of.places.push(place.code().to_string()),
                Chip::In(folder) => one_of.add_folder(connection, folder)?,
                Chip::Is(state) => plan.limits.push(state_limit(*state, query)),
                Chip::Has(content) => plan.add_content(*content),
                Chip::Case(number) => match expression::number(number) {
                    Some(number) => {
                        plan.fixed.push(number);
                        plan.has_number = true;
                    }
                    None => plan.limits.push(NEVER.into()),
                },
                Chip::Before(day) => plan.range.1 = plan.range.1.min(start_of(*day)),
                Chip::After(day) => plan.range.0 = plan.range.0.max(start_of(*day)),
            }
        }
        if !accounts.is_empty() {
            plan.fixed.push(expression::marks(&accounts));
        }
        plan.limits.extend(one_of.limits());
        for term in plan.terms_mut().filter(|term| term.is_address()) {
            term.is_whole = stands_whole(connection, term)?;
        }
        Ok(plan)
    }

    fn add_person(&mut self, columns: Columns, name: &str) {
        let terms: Vec<Term> = name.split_whitespace().filter_map(Term::new).collect();
        if terms.is_empty() {
            self.limits.push(NEVER.into());
        } else {
            self.people.push(PersonTerms { columns, terms });
        }
    }

    fn add_content(&mut self, content: Content) {
        match (content, content_mark(content)) {
            (_, Some(mark)) => self.fixed.push(expression::marks(&[mark.to_owned()])),
            (Content::Mark(mark), None) => {
                self.limits
                    .push(format!("m.marks & {} <> 0", mark_bit(mark)));
            }
            (_, None) => {}
        }
    }

    /// Every word that may be misspelt.
    pub fn terms_mut(&mut self) -> impl Iterator<Item = &mut Term> {
        let people = self.people.iter_mut().flat_map(|person| &mut person.terms);
        self.words.iter_mut().chain(people)
    }

    /// The expression for subjects, people and file names; `None` when the
    /// query has nothing for an index.
    pub fn in_headers(&self, columns: Columns) -> Option<String> {
        let words = expression::terms(&self.words, columns, true);
        joined(
            words
                .into_iter()
                .chain(self.in_people())
                .chain(self.fixed.clone()),
        )
    }

    /// The expression for whole texts, without the people: their beginnings
    /// may be too short for this index. `None` when no text is asked for.
    pub fn in_texts(&self) -> Option<String> {
        let words = expression::terms(&self.words, Columns::All, false);
        if words.is_none() && !self.has_number {
            return None;
        }
        joined(words.into_iter().chain(self.fixed.clone()))
    }

    /// The people alone.
    pub fn in_people(&self) -> Option<String> {
        joined(
            self.people
                .iter()
                .filter_map(|person| expression::terms(&person.terms, person.columns, true)),
        )
    }

    /// The conditions on `messages m`, each behind an AND.
    pub fn limits(&self) -> String {
        self.limits
            .iter()
            .map(|limit| format!(" AND ({limit})"))
            .collect()
    }
}

/// Limits of which a message can meet only one of a kind.
#[derive(Default)]
struct Alternatives {
    kinds: Vec<String>,
    places: Vec<String>,
    roles: Vec<String>,
    folders: Vec<String>,
    is_in_folder: bool,
}

impl Alternatives {
    fn add_folder(
        &mut self,
        connection: &Connection,
        folder: &SearchedFolder,
    ) -> rusqlite::Result<()> {
        self.is_in_folder = true;
        match folder {
            SearchedFolder::Role(role) => self.roles.push(role_code(*role).to_string()),
            SearchedFolder::Named(name) => {
                self.folders.extend(folders_named(connection, name)?);
            }
        }
        Ok(())
    }

    fn limits(self) -> impl Iterator<Item = String> {
        let one_of = |column: &str, codes: &[String]| {
            (!codes.is_empty()).then(|| format!("m.{column} IN ({})", codes.join(", ")))
        };
        let folders: Vec<String> = [one_of("role", &self.roles), one_of("folder", &self.folders)]
            .into_iter()
            .flatten()
            .collect();
        let folders = match folders.is_empty() {
            true => NEVER.into(),
            false => folders.join(" OR "),
        };
        [
            one_of("kind", &self.kinds),
            one_of("place", &self.places).map(|places| format!("{places} AND {HAS_PLACE}")),
            self.is_in_folder.then_some(folders),
        ]
        .into_iter()
        .flatten()
    }
}

/// Whether somebody has this very address. Then longer ones that begin with it
/// are not meant, and looking for them would read most of the index: many
/// addresses end alike.
fn stands_whole(connection: &Connection, address: &Term) -> rusqlite::Result<bool> {
    connection
        .prepare_cached("SELECT 1 FROM search_headers WHERE search_headers MATCH ?1 LIMIT 1")?
        .exists([address.whole()])
}

fn joined(parts: impl IntoIterator<Item = String>) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().map(|part| format!("({part})")).collect();
    (!parts.is_empty()).then(|| parts.join(" AND "))
}

fn state_limit(state: Trait, query: &SearchQuery) -> String {
    match state {
        Trait::Unread => "m.seen = 0".into(),
        Trait::OlderUnread => match query.started {
            Some(started) => format!("m.seen = 0 AND m.id < {}", first_at(started)),
            None => NEVER.into(),
        },
        Trait::Starred => "m.flagged = 1".into(),
        Trait::Answered => ANSWERED.into(),
        Trait::Draft => "m.role = 2".into(),
    }
}

/// The numbers of the folders that are shown under this name.
fn folders_named(connection: &Connection, name: &str) -> rusqlite::Result<Vec<String>> {
    let name = fold(name).into_owned();
    let mut statement = connection.prepare_cached("SELECT id, display_name FROM folders")?;
    let folders = statement
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(folders
        .into_iter()
        .filter(|(_, shown)| {
            let shown = fold(shown);
            shown == name
                || shown
                    .strip_suffix(name.as_str())
                    .is_some_and(|before| before.ends_with(['/', '.']))
        })
        .map(|(id, _)| id.to_string())
        .collect())
}

/// The first id of a day where the user is. A day without a midnight begins an
/// hour later.
fn start_of(day: NaiveDate) -> i64 {
    let midnight = day.and_time(NaiveTime::MIN);
    let start = [TimeDelta::zero(), TimeDelta::hours(1)]
        .into_iter()
        .filter_map(|later| midnight.checked_add_signed(later))
        .find_map(|time| Local.from_local_datetime(&time).earliest())
        .map_or_else(|| Utc.from_utc_datetime(&midnight), |time| time.to_utc());
    first_at(start)
}
