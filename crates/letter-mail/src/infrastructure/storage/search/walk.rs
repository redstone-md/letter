//! Goes through the results of a plan from the newest to the oldest.

use std::collections::{BTreeSet, HashSet};

use rusqlite::{Connection, Rows, params};

use super::{expression::Columns, plan::Plan};

/// The messages of a search, each once.
#[derive(Debug, Default)]
pub(super) struct Found {
    /// The newest first.
    pub ids: Vec<i64>,
    /// Numbers of the accounts that have one of them.
    pub accounts: BTreeSet<i64>,
    /// More were found than were counted.
    pub has_more: bool,
}

/// One copy of a message.
#[derive(Debug, Clone, Copy)]
struct Hit {
    id: i64,
    account: i64,
    /// This copy stands for the message in places, so no other one does.
    is_shown: bool,
}

/// Every index gives its rows sorted by date, so nothing older is read than
/// what is counted. `words` are the columns that must hold the words.
pub(super) fn walk(
    connection: &Connection,
    plan: &Plan,
    words: Columns,
    limit: usize,
) -> rusqlite::Result<Found> {
    let limits = plan.limits();
    let (first, below) = plan.range;
    let in_headers = plan.in_headers(words);
    let in_texts = (words == Columns::All).then(|| plan.in_texts()).flatten();
    let in_people = in_texts.as_ref().and_then(|_| plan.in_people());

    let mut headers = connection.prepare_cached(&match &in_headers {
        Some(_) => matching("search_headers", &limits),
        // Nothing is asked of an index; ?1 takes part to keep one set of
        // parameters.
        None => format!(
            "SELECT m.id, m.account, m.shown FROM messages m INDEXED BY messages_searched
             WHERE ?1 IS NULL AND m.id >= ?2 AND m.id < ?3{limits} ORDER BY m.id DESC"
        ),
    })?;
    let mut texts = connection.prepare_cached(&matching("search_texts", &limits))?;
    let mut people = connection.prepare_cached(
        "SELECT rowid, 0, 0 FROM search_headers
         WHERE search_headers MATCH ?1 AND rowid >= ?2 AND rowid < ?3 ORDER BY rowid DESC",
    )?;

    let mut headers = Hits::new(headers.query(params![in_headers, first, below])?)?;
    let mut texts = match in_texts {
        Some(words) => Hits::new(texts.query(params![words, first, below])?)?,
        None => Hits::default(),
    };
    let mut people = match in_people {
        Some(people_only) => Some(Hits::new(people.query(params![
            people_only,
            first,
            below
        ])?)?),
        None => None,
    };

    let mut copies = Copies::new(connection);
    let mut found = Found::default();
    loop {
        if let Some(people) = &mut people {
            meet(&mut texts, people)?;
        }
        let hit = match (headers.next, texts.next) {
            (None, None) => break,
            (Some(one), Some(other)) if one.id == other.id => {
                texts.advance()?;
                headers.advance()?;
                one
            }
            (Some(one), other) if other.is_none_or(|other| one.id > other.id) => {
                headers.advance()?;
                one
            }
            (_, Some(other)) => {
                texts.advance()?;
                other
            }
            (Some(one), None) => {
                headers.advance()?;
                one
            }
        };
        if !copies.is_first(hit)? {
            continue;
        }
        if found.ids.len() == limit {
            found.has_more = true;
            break;
        }
        found.ids.push(hit.id);
        found.accounts.insert(hit.account);
    }
    Ok(found)
}

fn matching(index: &str, limits: &str) -> String {
    format!(
        "SELECT m.id, m.account, m.shown
         FROM {index} f CROSS JOIN messages m INDEXED BY messages_searched ON m.id = f.rowid
         WHERE f.{index} MATCH ?1 AND f.rowid >= ?2 AND f.rowid < ?3{limits}
         ORDER BY f.rowid DESC"
    )
}

/// Moves both on until they stand at the same message or one of them ends.
fn meet(texts: &mut Hits<'_>, people: &mut Hits<'_>) -> rusqlite::Result<()> {
    while let Some(text) = texts.next {
        match people.next {
            None => texts.next = None,
            Some(person) if person.id == text.id => return Ok(()),
            Some(person) if person.id > text.id => people.advance()?,
            Some(_) => texts.advance()?,
        }
    }
    Ok(())
}

/// Rows with the next one in sight.
#[derive(Default)]
struct Hits<'a> {
    rows: Option<Rows<'a>>,
    next: Option<Hit>,
}

impl<'a> Hits<'a> {
    fn new(rows: Rows<'a>) -> rusqlite::Result<Self> {
        let mut hits = Self {
            rows: Some(rows),
            next: None,
        };
        hits.advance()?;
        Ok(hits)
    }

    fn advance(&mut self) -> rusqlite::Result<()> {
        let row = match &mut self.rows {
            Some(rows) => rows.next()?,
            None => None,
        };
        self.next = match row {
            Some(row) => Some(Hit {
                id: row.get(0)?,
                account: row.get(1)?,
                is_shown: row.get(2)?,
            }),
            None => None,
        };
        Ok(())
    }
}

/// Knows which messages were met before in another folder.
struct Copies<'a> {
    connection: &'a Connection,
    met: HashSet<i64>,
}

impl<'a> Copies<'a> {
    fn new(connection: &'a Connection) -> Self {
        Self {
            connection,
            met: HashSet::new(),
        }
    }

    /// Only copies that do not stand for the message have to be compared: of
    /// the others there is one for each message.
    fn is_first(&mut self, hit: Hit) -> rusqlite::Result<bool> {
        if hit.is_shown {
            return Ok(self.met.insert(hit.id));
        }
        let copies: Vec<i64> = self
            .connection
            .prepare_cached(
                "SELECT o.id FROM messages m CROSS JOIN messages o
                     ON o.account = m.account AND o.stamp = m.stamp
                 WHERE m.id = ?1",
            )?
            .query_map([hit.id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let is_first = !copies.iter().any(|copy| self.met.contains(copy));
        self.met.extend(copies);
        Ok(is_first)
    }
}
