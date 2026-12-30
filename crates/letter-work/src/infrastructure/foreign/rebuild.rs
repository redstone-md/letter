//! Copies the rows of a file of unknown origin into tables that we made. Its
//! triggers, views and indexes stay behind, and so does all that does not fit.

use std::{collections::BTreeSet, path::Path, str};

use chrono::{DateTime, Utc};
use rusqlite::{
    Connection, OpenFlags, Statement, config::DbConfig, params_from_iter, types::ValueRef,
};

use super::check::check;
use crate::{error::WorkError, migrations::Migrations};

/// What only the computer knows that wrote it. The counts are made again by
/// the triggers.
const LEFT_OUT: &[&str] = &[
    "health",
    "mail_counts",
    "mailbox_space",
    "meta",
    "run_log",
    "signals",
    "traffic",
];
/// Above any number that a program counts up to, and far enough below the end
/// that adding to it does no harm.
const HIGHEST_ID: i64 = 1 << 48;
const LARGEST_VALUE: usize = 128 * 1024 * 1024;

/// Writes a new file with what `source` holds, in the newest layout.
pub(crate) fn rebuild(source: &Path, layout: i64, target: &Path) -> Result<(), WorkError> {
    let source = open(source)?;
    if Migrations::version(&source)? != layout {
        return Err(damaged("the layout is not the one it names"));
    }
    let way = Migrations::up_to(layout).ok_or_else(|| damaged("unknown layout"))?;
    let mut own = Connection::open(target)?;
    // A file that is lost with the power is simply made again.
    own.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
    way.run(&mut own, None)?;
    let writing = own.transaction()?;
    let tables = tables(&writing)?;
    if tables != self::tables(&source)? {
        return Err(damaged("other tables than expected"));
    }
    let wanted = |table: &&String| !LEFT_OUT.contains(&table.as_str());
    for table in tables.iter().filter(wanted) {
        copy(&source, &writing, table)?;
    }
    writing.commit()?;
    Migrations::default().run(&mut own, None)?;
    check(&own)
}

/// Nothing that stands in the file runs.
fn open(path: &Path) -> Result<Connection, WorkError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let source = Connection::open_with_flags(path, flags)?;
    source.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    source.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    source.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
    source.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)?;
    source.execute_batch("PRAGMA cell_size_check = ON; PRAGMA mmap_size = 0;")?;
    let answer: String = source.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if answer == "ok" {
        Ok(source)
    } else {
        Err(WorkError::Damaged(answer))
    }
}

/// The names of the plain tables; a view with the name of one is none.
pub(crate) fn tables(connection: &Connection) -> Result<BTreeSet<String>, WorkError> {
    let mut statement = connection.prepare(
        "SELECT name FROM pragma_table_list
         WHERE schema = 'main' AND type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
    )?;
    let names = statement.query_map([], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

struct Column {
    name: String,
    kind: String,
    /// It numbers the rows of this table, or names one of another.
    is_id: bool,
}

impl Column {
    /// The columns of one of our tables.
    fn all(own: &Connection, table: &str) -> Result<Vec<Self>, WorkError> {
        let mut statement = own.prepare(
            "SELECT name, type, type = 'INTEGER' AND (
                 pk = 1 AND 1 = (SELECT COUNT(*) FROM pragma_table_xinfo(?1) WHERE pk > 0)
                 OR name IN (SELECT \"from\" FROM pragma_foreign_key_list(?1)))
             FROM pragma_table_xinfo(?1)",
        )?;
        let columns = statement.query_map([table], |row| {
            Ok(Self {
                name: row.get(0)?,
                kind: row.get(1)?,
                is_id: row.get(2)?,
            })
        })?;
        Ok(columns.collect::<Result<_, _>>()?)
    }

    fn accepts(&self, value: ValueRef<'_>) -> bool {
        match value {
            ValueRef::Null => true,
            ValueRef::Integer(number) if self.is_id => (0..HIGHEST_ID).contains(&number),
            // Every other number is a date, or smaller than one. Mail bears dates
            // before 1970, and one without a date counts as the last of all.
            ValueRef::Integer(number) => {
                let dates = [DateTime::<Utc>::MIN_UTC, DateTime::<Utc>::MAX_UTC];
                let [first, last] = dates.map(|date| date.timestamp_millis());
                self.kind == "INTEGER" && (first..=last).contains(&number)
            }
            ValueRef::Text(text) => {
                self.kind == "TEXT" && text.len() <= LARGEST_VALUE && str::from_utf8(text).is_ok()
            }
            ValueRef::Blob(bytes) => self.kind == "BLOB" && bytes.len() <= LARGEST_VALUE,
            ValueRef::Real(_) => false,
        }
    }
}

fn copy(source: &Connection, own: &Connection, table: &str) -> Result<(), WorkError> {
    let columns = Column::all(own, table)?;
    let expected: BTreeSet<_> = columns.iter().map(|column| column.name.clone()).collect();
    if names_of(source, table)? != expected {
        return Err(damaged(&format!("other columns than expected in {table}")));
    }
    let names: Vec<_> = columns
        .iter()
        .map(|column| format!("\"{}\"", column.name))
        .collect();
    let names = names.join(", ");
    let places = vec!["?"; columns.len()].join(", ");
    let mut read = source.prepare(&format!("SELECT {names} FROM \"{table}\""))?;
    let mut write = own.prepare(&format!(
        "INSERT INTO \"{table}\"({names}) VALUES({places})"
    ))?;
    copy_rows(&columns, &mut read, &mut write).map_err(|error| in_table(error, table))
}

fn copy_rows(
    columns: &[Column],
    read: &mut Statement<'_>,
    write: &mut Statement<'_>,
) -> Result<(), WorkError> {
    let mut rows = read.query([])?;
    while let Some(row) = rows.next()? {
        let mut values = Vec::with_capacity(columns.len());
        for (index, column) in columns.iter().enumerate() {
            let value = row.get_ref(index)?;
            if !column.accepts(value) {
                return Err(damaged(&format!("a value of {}", column.name)));
            }
            values.push(value);
        }
        write.execute(params_from_iter(values))?;
    }
    Ok(())
}

/// Hidden and computed columns as well.
fn names_of(source: &Connection, table: &str) -> Result<BTreeSet<String>, WorkError> {
    let mut statement = source.prepare("SELECT name FROM pragma_table_xinfo(?1)")?;
    let names = statement.query_map([table], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

fn in_table(error: WorkError, table: &str) -> WorkError {
    match error {
        WorkError::Damaged(what) => WorkError::Damaged(format!("{what} in {table}")),
        other => other,
    }
}

pub(super) fn damaged(what: &str) -> WorkError {
    WorkError::Damaged(what.to_owned())
}
