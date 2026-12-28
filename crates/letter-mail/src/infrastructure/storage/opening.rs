use std::{
    fs,
    path::Path,
    sync::Mutex,
    thread::sleep,
    time::{Duration, Instant},
};

use rusqlite::{Connection, ErrorCode, TransactionBehavior};

use super::MailStore;
use crate::domain::error::MailError;

const SCHEMA: &str = include_str!("schema.sql");
const TRIGGERS: &str = include_str!("triggers.sql");
const SCHEMA_VERSION: i64 = 5;
/// The cache is the largest part of the memory that a store holds.
const SETTINGS: &str = "
    PRAGMA synchronous = NORMAL;
    PRAGMA foreign_keys = ON;
    PRAGMA busy_timeout = 5000;
    PRAGMA cache_size = -16000;
    PRAGMA journal_size_limit = 67108864;";
/// As long as SQLite itself waits for another program.
const PATIENCE: Duration = Duration::from_secs(5);

impl MailStore {
    pub fn open(path: &Path) -> Result<Self, MailError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(MailError::Directory)?;
        }
        let writer = prepare(Connection::open(path)?)?;
        let reader = Connection::open(path)?;
        reader.execute_batch(SETTINGS)?;
        reader.pragma_update(None, "query_only", true)?;
        Ok(Self {
            writer: Mutex::new(writer),
            reader: Some(Mutex::new(reader)),
        })
    }

    pub fn in_memory() -> Result<Self, MailError> {
        Ok(Self {
            writer: Mutex::new(prepare(Connection::open_in_memory()?)?),
            reader: None,
        })
    }
}

fn prepare(mut connection: Connection) -> rusqlite::Result<Connection> {
    // It counts only before the first table and is ignored afterwards.
    connection.pragma_update(None, "page_size", 8192)?;
    connection.execute_batch(SETTINGS)?;
    keep_a_log(&connection)?;
    // Tables of an older layout refer to each other in an unknown order.
    connection.pragma_update(None, "foreign_keys", false)?;
    // The window and the server for other programs may start together.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        // The store is a copy of the server, so another layout, older or
        // newer, is downloaded again.
        drop_everything(&transaction)?;
        transaction.execute_batch(SCHEMA)?;
        transaction.execute_batch(TRIGGERS)?;
        transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    transaction.commit()?;
    connection.pragma_update(None, "foreign_keys", true)?;
    // One that starts by reading fails at once when the other program wrote
    // meanwhile; one that starts by writing waits for it.
    connection.set_transaction_behavior(TransactionBehavior::Immediate);
    Ok(connection)
}

/// Turns on the write-ahead log. The file remembers it. When two programs do
/// this to a new file, SQLite refuses one of them without waiting.
fn keep_a_log(connection: &Connection) -> rusqlite::Result<()> {
    let start = Instant::now();
    loop {
        match connection.pragma_update(None, "journal_mode", "WAL") {
            Err(error)
                if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
                    && start.elapsed() < PATIENCE =>
            {
                sleep(Duration::from_millis(10));
            }
            done => return done,
        }
    }
}

fn drop_everything(connection: &Connection) -> rusqlite::Result<()> {
    // The shadow tables of a search index go with their virtual table.
    let tables: Vec<String> = connection
        .prepare(
            "SELECT name FROM pragma_table_list
             WHERE schema = 'main' AND type IN ('table', 'virtual') AND name NOT LIKE 'sqlite_%'
             ORDER BY type",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for table in tables {
        connection.execute_batch(&format!("DROP TABLE \"{table}\""))?;
    }
    Ok(())
}
