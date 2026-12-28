//! A case as it stood before the user changed it, for undo.

use letter_attention::{CaseId, PortError};
use rusqlite::{Connection, params_from_iter, types::Value};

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
    /// deleted meanwhile. Messages that joined it since stay in it.
    pub fn restore(&self, snapshot: &CaseSnapshot) -> Result<(), PortError> {
        self.write(|work| {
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
