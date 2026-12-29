//! The address book. An address is the same everywhere; who belongs together is
//! what the user said on either computer.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};

use super::AddedWork;
use crate::{error::WorkError, infrastructure::people::tree::Tree};

/// The address that stands for an entry: its own, else one further down. Only
/// entries whose addresses were separated have none.
const STANDS_FOR: &str = "WITH RECURSIVE below(id, depth) AS (
        SELECT ?1, 0 UNION
        SELECT p.id, depth + 1 FROM stage.people p JOIN below ON p.merged_into = below.id)
    SELECT email FROM stage.person_addresses JOIN below ON person = below.id
    ORDER BY depth, email LIMIT 1";

/// Joined last to first: who stands lowest is put under the next one before
/// that one moves.
const JOINED: &str = "WITH RECURSIVE found(id, depth) AS (
        SELECT id, 0 FROM stage.people WHERE merged_into IS NULL
        UNION ALL
        SELECT p.id, depth + 1 FROM stage.people p JOIN found ON p.merged_into = found.id)
    SELECT p.merged_into, p.id FROM stage.people p JOIN found USING(id)
    WHERE p.merged_into IS NOT NULL ORDER BY depth DESC, p.id";

/// The later moment and the name of that moment count, as in `Book::learn`.
const LEARN: &str = "UPDATE main.person_addresses SET
        name = CASE WHEN (s.is_own_name, COALESCE(s.name_from, 0), s.name) >
                (person_addresses.is_own_name, COALESCE(person_addresses.name_from, 0),
                    person_addresses.name)
            THEN s.name ELSE person_addresses.name END,
        is_own_name = MAX(s.is_own_name, person_addresses.is_own_name),
        name_from = CASE WHEN s.is_own_name = person_addresses.is_own_name
            THEN MAX(COALESCE(s.name_from, person_addresses.name_from),
                COALESCE(person_addresses.name_from, s.name_from))
            WHEN s.is_own_name THEN s.name_from ELSE person_addresses.name_from END,
        heard_at = MAX(COALESCE(s.heard_at, person_addresses.heard_at),
            COALESCE(person_addresses.heard_at, s.heard_at)),
        forgotten_at = MAX(COALESCE(s.forgotten_at, person_addresses.forgotten_at),
            COALESCE(person_addresses.forgotten_at, s.forgotten_at))
    FROM stage.person_addresses s WHERE s.email = person_addresses.email";

const USES: &str = "INSERT INTO main.address_uses SELECT * FROM stage.address_uses WHERE 1
    ON CONFLICT(email, account) DO UPDATE SET written_at = MAX(written_at, excluded.written_at)";

pub(super) fn merge_people(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    added.addresses = add_addresses(work)?;
    work.execute(LEARN, [])?;
    work.execute(USES, [])?;
    let entries = entries(work)?;
    let tree = Tree(work);
    let mut joined = work.prepare(JOINED)?;
    let mut rows = joined.query([])?;
    while let Some(row) = rows.next()? {
        let pair = (entries.get(&row.get(0)?), entries.get(&row.get(1)?));
        if let (Some(into), Some(other)) = pair {
            tree.merge(*into, *other)?;
        }
    }
    give_names(work, &entries)?;
    let mut roots = Vec::new();
    for entry in entries.values() {
        roots.push(tree.root(*entry)?);
    }
    roots.sort_unstable();
    roots.dedup();
    roots.into_iter().try_for_each(|root| tree.index(root))
}

fn add_addresses(work: &Connection) -> Result<usize, WorkError> {
    let mut statement = work.prepare(
        "SELECT email FROM stage.person_addresses
         WHERE email NOT IN (SELECT email FROM main.person_addresses) ORDER BY email",
    )?;
    let emails = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut add = work.prepare(
        "INSERT INTO main.person_addresses(email, person, name, search) VALUES(?1, ?2, '', '')",
    )?;
    for email in &emails {
        add.execute(params![email, Tree(work).new_entry()?])?;
    }
    Ok(emails.len())
}

/// The entry here for each entry there that has an address at all.
fn entries(work: &Connection) -> Result<HashMap<i64, i64>, WorkError> {
    let mut stands_for = work.prepare(STANDS_FOR)?;
    let mut statement = work.prepare("SELECT id FROM stage.people")?;
    let mut rows = statement.query([])?;
    let mut entries = HashMap::new();
    while let Some(row) = rows.next()? {
        let there: i64 = row.get(0)?;
        let email: Option<String> = stands_for.query_row([there], |row| row.get(0)).optional()?;
        let here = match email {
            Some(email) => Tree(work).entry_of(&email)?,
            None => None,
        };
        entries.extend(here.map(|here| (there, here)));
    }
    Ok(entries)
}

/// A name that the user gave here stays.
fn give_names(work: &Connection, entries: &HashMap<i64, i64>) -> Result<(), WorkError> {
    let mut statement =
        work.prepare("SELECT id, name FROM stage.people WHERE name IS NOT NULL ORDER BY id")?;
    let mut rows = statement.query([])?;
    let mut give =
        work.prepare("UPDATE main.people SET name = ?2 WHERE id = ?1 AND name IS NULL")?;
    while let Some(row) = rows.next()? {
        if let Some(entry) = entries.get(&row.get(0)?) {
            give.execute(params![entry, row.get::<_, String>(1)?])?;
        }
    }
    Ok(())
}
