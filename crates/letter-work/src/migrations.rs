//! Numbered changes of the layout, each after a copy of the file.

use rusqlite::{Connection, TransactionBehavior};

use crate::{copies::Copies, error::WorkError};

/// File `001` leads to version 1, and so on.
const MIGRATIONS: &[&str] = &[include_str!("../migrations/001_first.sql")];

/// The layout a program knows and the way to it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Migrations {
    steps: &'static [&'static str],
}

impl Default for Migrations {
    fn default() -> Self {
        Self { steps: MIGRATIONS }
    }
}

impl Migrations {
    pub fn version(connection: &Connection) -> Result<i64, WorkError> {
        Ok(connection.query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    /// The program that is needed for the file, when this one is too old.
    pub fn needed(self, connection: &Connection) -> Result<Option<String>, WorkError> {
        let version = Self::version(connection)?;
        if version <= self.newest() {
            return Ok(None);
        }
        let program = connection
            .query_row(
                "SELECT value FROM meta WHERE name = 'written_by'",
                [],
                |row| row.get(0),
            )
            .unwrap_or_else(|_| format!("with data version {version}"));
        Ok(Some(program))
    }

    /// Each step is one transaction, so an interrupted one starts again.
    pub fn run(
        self,
        connection: &mut Connection,
        copies: Option<&Copies>,
    ) -> Result<(), WorkError> {
        loop {
            let version = Self::version(connection)?;
            if version >= self.newest() {
                return Ok(());
            }
            if let Some(copies) = copies.filter(|_| version > 0) {
                copies.write_before(connection, version)?;
            }
            let step = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            // Another process may have been faster.
            if Self::version(&step)? == version {
                step.execute_batch(self.steps[usize::try_from(version).unwrap_or_default()])?;
                step.execute(
                    "INSERT INTO meta(name, value) VALUES('written_by', ?1)
                     ON CONFLICT(name) DO UPDATE SET value = excluded.value",
                    [env!("CARGO_PKG_VERSION")],
                )?;
                step.pragma_update(None, "user_version", version + 1)?;
            }
            step.commit()?;
        }
    }

    fn newest(self) -> i64 {
        i64::try_from(self.steps.len()).unwrap_or(i64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &[&str] = &[
        MIGRATIONS[0],
        "ALTER TABLE objects ADD COLUMN note TEXT NOT NULL DEFAULT 'none';",
    ];
    const BROKEN: &[&str] = &[
        MIGRATIONS[0],
        "DROP TABLE objects; ALTER TABLE nothing ADD COLUMN x;",
    ];

    fn file() -> (tempfile::TempDir, Connection, Copies) {
        let folder = tempfile::tempdir().expect("folder");
        let mut connection = Connection::open(folder.path().join("work.sqlite3")).expect("file");
        let copies = Copies::new(&folder.path().join("copies"));
        Migrations::default()
            .run(&mut connection, Some(&copies))
            .expect("first layout");
        connection
            .execute(
                "INSERT INTO objects(kind, value) VALUES('host', 'web-1')",
                [],
            )
            .expect("row");
        (folder, connection, copies)
    }

    #[test]
    fn a_change_keeps_the_rows_and_a_copy_of_the_old_file() {
        let (_folder, mut connection, copies) = file();
        assert!(copies.newest_first().expect("copies").is_empty());

        let next = Migrations { steps: TWO };
        next.run(&mut connection, Some(&copies)).expect("change");

        let row: String = connection
            .query_row("SELECT value || note FROM objects", [], |row| row.get(0))
            .expect("row");
        assert_eq!(row, "web-1none");
        let copy = &copies.newest_first().expect("copies")[0].0;
        let old = Connection::open(copy).expect("copy");
        assert_eq!(Migrations::version(&old).expect("version"), 1);
        assert!(
            Migrations::default()
                .needed(&connection)
                .expect("read")
                .is_some()
        );
    }

    #[test]
    fn a_failed_change_changes_nothing() {
        let (_folder, mut connection, copies) = file();

        let next = Migrations { steps: BROKEN };
        assert!(next.run(&mut connection, Some(&copies)).is_err());

        assert_eq!(Migrations::version(&connection).expect("version"), 1);
        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM objects", [], |row| row.get(0))
            .expect("rows");
        assert_eq!(rows, 1);
    }
}
