//! A case as it stood before the user changed it, for undo.

use letter_attention::{CaseId, MessageKey, PortError};
use rusqlite::{Connection, params_from_iter, types::Value};

use super::cases::Cases;
use crate::{error::WorkError, store::WorkStore};

/// The tables of a case, each with the column that names it and what happens
/// to a row that is there again.
const TABLES: [(&str, &str, Again); 3] = [
    ("cases", "id", Again::Replace),
    ("case_messages", "case_id", Again::Leave),
    ("case_objects", "case_id", Again::Leave),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Again {
    Replace,
    /// Mail that came in the meantime keeps its place.
    Leave,
}

/// Everything `work.db` holds about one case. It lives as long as the undo
/// that it belongs to and is not stored.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseSnapshot {
    id: CaseId,
    tables: Vec<Rows>,
}

#[derive(Debug, Clone, PartialEq)]
struct Rows {
    columns: Vec<String>,
    values: Vec<Vec<Value>>,
}

impl CaseSnapshot {
    pub fn id(&self) -> CaseId {
        self.id
    }

    fn messages(&self) -> impl Iterator<Item = MessageKey> {
        let rows = TABLES.iter().zip(&self.tables);
        let rows = rows.filter(|((table, ..), _)| *table == "case_messages");
        rows.flat_map(|(_, rows)| {
            let column = rows.columns.iter().position(|name| name == "message");
            let cells = rows.values.iter().filter_map(move |row| row.get(column?));
            cells.filter_map(|cell| match cell {
                Value::Text(key) => key.clone().try_into().ok(),
                _ => None,
            })
        })
    }
}

impl WorkStore {
    /// `None` when there is no such case.
    pub fn snapshot(&self, case: CaseId) -> Result<Option<CaseSnapshot>, PortError> {
        self.read(|work| {
            let tables = TABLES
                .iter()
                .map(|(table, name, _)| rows_of(work, table, name, case))
                .collect::<Result<Vec<_>, _>>()?;
            let is_there = tables.first().is_some_and(|rows| !rows.values.is_empty());
            Ok(is_there.then_some(CaseSnapshot { id: case, tables }))
        })
    }

    /// Puts a case back as it stood, under its old number, also when it was
    /// deleted meanwhile. Messages that joined it since stay in it. Its own
    /// mail comes back from a case that took it since, which goes when nothing
    /// else is in it: the same mail must not stand on Now twice.
    pub fn restore(&self, snapshot: &CaseSnapshot) -> Result<(), PortError> {
        self.write(|work| {
            let cases = Cases(work);
            for message in snapshot.messages() {
                if cases.id_of(&message)?.is_some_and(|id| id != snapshot.id) {
                    cases.detach(&message)?;
                }
            }
            for ((table, name, again), rows) in TABLES.iter().zip(&snapshot.tables) {
                put_back(work, table, name, *again, rows)?;
            }
            Ok(())
        })
    }
}

fn rows_of(work: &Connection, table: &str, name: &str, case: CaseId) -> Result<Rows, WorkError> {
    let mut statement = work.prepare(&format!("SELECT * FROM {table} WHERE {name} = ?1"))?;
    let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let values = statement
        .query_map([case.0], |row| {
            (0..columns.len()).map(|index| row.get(index)).collect()
        })?
        .collect::<Result<_, _>>()?;
    Ok(Rows { columns, values })
}

fn put_back(
    work: &Connection,
    table: &str,
    name: &str,
    again: Again,
    rows: &Rows,
) -> Result<(), WorkError> {
    let marks = vec!["?"; rows.columns.len()].join(", ");
    let then = match again {
        Again::Leave => "ON CONFLICT DO NOTHING".to_owned(),
        Again::Replace => {
            let changes: Vec<_> = rows
                .columns
                .iter()
                .map(|column| format!("{column} = excluded.{column}"))
                .collect();
            format!("ON CONFLICT ({name}) DO UPDATE SET {}", changes.join(", "))
        }
    };
    let mut statement = work.prepare(&format!(
        "INSERT INTO {table} ({}) VALUES ({marks}) {then}",
        rows.columns.join(", ")
    ))?;
    for values in &rows.values {
        statement.execute(params_from_iter(values))?;
    }
    Ok(())
}
