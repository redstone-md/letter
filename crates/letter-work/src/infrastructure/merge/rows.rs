//! Rows of one table on their way from `stage` to the same table here.

use rusqlite::{Connection, Params};

use crate::error::WorkError;

/// Old and new numbers, by the kind of what they count.
const NUMBERS: &str = "
    CREATE TEMP TABLE numbers(
        kind TEXT NOT NULL, old INTEGER NOT NULL, new INTEGER NOT NULL,
        -- new: it is added; taken: it is here, and the word from there counts;
        -- known: it is here; gone: only its number is still named.
        way TEXT NOT NULL,
        PRIMARY KEY(kind, old)) WITHOUT ROWID;
    CREATE INDEX temp.numbers_new ON numbers(kind, new);";

pub(super) fn begin_numbers(work: &Connection) -> Result<(), WorkError> {
    Ok(work.execute_batch(NUMBERS)?)
}

pub(super) fn forget_numbers(work: &Connection) -> Result<(), WorkError> {
    Ok(work.execute_batch("DROP TABLE temp.numbers")?)
}

/// Gives each row of a table that has no number yet the next free one. `kind`
/// is the name of the table; `which` speaks of it as `s`.
pub(super) fn number_new(work: &Connection, table: &str, which: &str) -> Result<usize, WorkError> {
    Ok(work.execute(
        &format!(
            "INSERT INTO temp.numbers
             SELECT ?1, id, (SELECT {HIGHEST}) + row_number() OVER (ORDER BY id), 'new'
             FROM stage.{table} s
             WHERE id NOT IN (SELECT old FROM temp.numbers WHERE kind = ?1) AND ({which})",
            HIGHEST = highest(table),
        ),
        [table],
    )?)
}

/// The highest number a table ever gave. Some are used elsewhere after their
/// row is gone.
pub(super) fn highest(table: &str) -> String {
    format!(
        "MAX(COALESCE((SELECT MAX(id) FROM main.{table}), 0),
             COALESCE((SELECT seq FROM main.sqlite_sequence WHERE name = '{table}'), 0))"
    )
}

/// `INSERT` of whole rows. Columns that a later layout adds come along.
pub(super) struct Rows<'a> {
    pub table: &'a str,
    /// Columns that do not stay as they are, with their new value.
    pub changed: &'a [(&'a str, &'a str)],
    /// Joins, `WHERE` and `ORDER BY`; the row is `s`.
    pub from: &'a str,
    /// `ON CONFLICT`, or nothing.
    pub conflict: &'a str,
}

impl Rows<'_> {
    pub fn add(&self, work: &Connection, values: impl Params) -> Result<usize, WorkError> {
        let mut columns = Vec::new();
        let mut contents = Vec::new();
        let mut statement = work.prepare_cached(
            "SELECT name, pk > 0 AND type = 'INTEGER' AND name = 'id'
             FROM pragma_table_info(?1, 'main')",
        )?;
        let mut names = statement.query([self.table])?;
        while let Some(row) = names.next()? {
            let name: String = row.get(0)?;
            let changed = self.changed.iter().find(|(column, _)| *column == name);
            // A number that nobody named is given by SQLite.
            if changed.is_none() && row.get(1)? {
                continue;
            }
            contents.push(
                changed.map_or_else(|| format!("s.\"{name}\""), |(_, value)| (*value).to_owned()),
            );
            columns.push(format!("\"{name}\""));
        }
        let Self {
            table,
            from,
            conflict,
            ..
        } = self;
        let sql = format!(
            "INSERT INTO main.{table}({}) SELECT {} FROM stage.{table} s {from} {conflict}",
            columns.join(", "),
            contents.join(", "),
        );
        Ok(work.execute(&sql, values)?)
    }
}
