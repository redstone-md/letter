//! Numbered changes of the layout, each after a copy of the file.

use rusqlite::{Connection, TransactionBehavior};

use crate::{copies::Copies, error::WorkError};

/// File `001` leads to version 1, and so on.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_first.sql"),
    include_str!("../migrations/002_signals.sql"),
    include_str!("../migrations/003_drafts.sql"),
    include_str!("../migrations/004_jobs_and_quiet.sql"),
    include_str!("../migrations/005_writing_and_people.sql"),
    include_str!("../migrations/006_figures.sql"),
    include_str!("../migrations/007_planned_and_unsubscribed.sql"),
    include_str!("../migrations/008_views_and_space.sql"),
];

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
    /// References are not enforced meanwhile: replacing a table would delete
    /// every row that belongs to it. The caller switches them on afterwards.
    pub fn run(
        self,
        connection: &mut Connection,
        copies: Option<&Copies>,
    ) -> Result<(), WorkError> {
        connection.pragma_update(None, "foreign_keys", false)?;
        // A file that was just created has nothing to copy.
        let copies = match Self::version(connection)? {
            0 => None,
            _ => copies,
        };
        loop {
            let version = Self::version(connection)?;
            if version >= self.newest() {
                return Ok(());
            }
            if let Some(copies) = copies {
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

    /// The way to an earlier layout, `None` when it never existed.
    pub fn up_to(version: i64) -> Option<Self> {
        let steps = MIGRATIONS.get(..usize::try_from(version).ok()?)?;
        (!steps.is_empty()).then_some(Self { steps })
    }

    pub fn newest(self) -> i64 {
        i64::try_from(self.steps.len()).unwrap_or(i64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program of the past.
    const FIRST: Migrations = Migrations {
        steps: &[MIGRATIONS[0]],
    };
    const TWO: &[&str] = &[
        MIGRATIONS[0],
        "ALTER TABLE objects ADD COLUMN note TEXT NOT NULL DEFAULT 'none';",
    ];
    const BROKEN: &[&str] = &[
        MIGRATIONS[0],
        "DROP TABLE objects; ALTER TABLE nothing ADD COLUMN x;",
    ];

    /// How SQLite changes a table in ways `ALTER TABLE` cannot.
    const REBUILT: &[&str] = &[
        MIGRATIONS[0],
        "CREATE TABLE organisations_new(
             id TEXT PRIMARY KEY, name TEXT NOT NULL, answer_way TEXT NOT NULL) WITHOUT ROWID;
         INSERT INTO organisations_new SELECT id, name, answer_way FROM organisations;
         DROP TABLE organisations;
         ALTER TABLE organisations_new RENAME TO organisations;",
    ];

    fn file() -> (tempfile::TempDir, Connection, Copies) {
        let folder = tempfile::tempdir().expect("folder");
        let mut connection = Connection::open(folder.path().join("work.sqlite3")).expect("file");
        let copies = Copies::new(&folder.path().join("copies"));
        FIRST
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
        assert!(FIRST.needed(&connection).expect("read").is_some());
    }

    #[test]
    fn a_letter_of_the_first_composer_waits_for_its_new_place() {
        let (_folder, mut connection, copies) = file();
        let third = Migrations {
            steps: &MIGRATIONS[..3],
        };
        third.run(&mut connection, Some(&copies)).expect("drafts");
        let content = r#"{"to":"ops@example.com","body":"Dear"}"#;
        connection
            .execute("INSERT INTO drafts VALUES(1, 0, ?1)", [content])
            .expect("a draft");

        let now = Migrations::default();
        now.run(&mut connection, Some(&copies)).expect("change");

        let kept: String = connection
            .query_row("SELECT content FROM early_drafts", [], |row| row.get(0))
            .expect("the draft");
        assert_eq!(kept, content);
    }

    #[test]
    fn a_file_of_every_earlier_layout_opens() {
        for version in 0..=MIGRATIONS.len() {
            let folder = tempfile::tempdir().expect("folder");
            let copies = Copies::new(&folder.path().join("copies"));
            let mut connection = Connection::open_in_memory().expect("a file");
            let earlier = Migrations {
                steps: &MIGRATIONS[..version],
            };
            earlier.run(&mut connection, Some(&copies)).expect("a file");
            let now = Migrations::default();
            now.run(&mut connection, Some(&copies)).expect("change");
            assert_eq!(
                Migrations::version(&connection).expect("read"),
                now.newest()
            );
            // The youngest columns and tables are there.
            connection
                .execute_batch("SELECT planned_at FROM outbox; SELECT id FROM unsubscribed;")
                .expect("the layout of today");
        }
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

    #[test]
    fn a_rebuilt_table_keeps_the_rows_that_refer_to_it() {
        let (_folder, mut connection, copies) = file();
        connection
            .execute_batch(
                "INSERT INTO organisations(id, name, answer_way)
                     VALUES('host.example', 'Host Nord', 'panel');
                 INSERT INTO organisation_domains VALUES('host.example', 'host.example');",
            )
            .expect("rows");

        let next = Migrations { steps: REBUILT };
        next.run(&mut connection, Some(&copies)).expect("change");

        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM organisation_domains", [], |row| {
                row.get(0)
            })
            .expect("rows");
        assert_eq!(rows, 1);
    }
}
