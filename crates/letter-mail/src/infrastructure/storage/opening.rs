use std::{fs, path::Path, sync::Mutex};

use rusqlite::{Connection, TransactionBehavior};

use super::{
    MailStore,
    data_file::{DataFile, is_damage},
    log::keep_a_log,
    pending::Pending,
};
use crate::domain::error::MailError;

const SCHEMA: &str = include_str!("schema.sql");
const TRIGGERS: &str = include_str!("triggers.sql");
const SCHEMA_VERSION: i64 = 9;
/// The cache is the largest part of the memory that a store holds.
const SETTINGS: &str = "
    PRAGMA synchronous = NORMAL;
    PRAGMA foreign_keys = ON;
    PRAGMA busy_timeout = 5000;
    PRAGMA cache_size = -16000;
    PRAGMA journal_size_limit = 67108864;";

/// A damaged file is kept under this ending, the last one only.
const DAMAGED: &str = ".damaged";

impl MailStore {
    /// Opens the file, or creates it. Everything in it can be read again from
    /// the servers, so a damaged one is put aside and an empty one takes its
    /// place; `was_rebuilt` reports that.
    pub fn open(path: &Path) -> Result<Self, MailError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(MailError::Directory)?;
        }
        let file = DataFile::new(path);
        let _turn = file.turn().map_err(MailError::Directory)?;
        let opened = if file.is_suspect() {
            None
        } else {
            match connect(path) {
                Err(error) if is_damage(&error) => {
                    tracing::error!(%error, "the local mail is damaged");
                    None
                }
                opened => Some(opened?),
            }
        };
        let was_rebuilt = opened.is_none();
        let [writer, reader, searcher] = match opened {
            Some(connections) => connections,
            None => {
                file.put_aside(DAMAGED).map_err(MailError::Directory)?;
                connect(path)?
            }
        };
        Ok(Self {
            writer: Mutex::new(writer),
            reader: Some(Mutex::new(reader)),
            searcher: Some(Mutex::new(searcher)),
            file: Some(file),
            was_rebuilt,
            analysis: Mutex::default(),
            pending: Pending::default(),
        })
    }

    pub fn in_memory() -> Result<Self, MailError> {
        Ok(Self {
            writer: Mutex::new(prepare(Connection::open_in_memory()?)?),
            reader: None,
            searcher: None,
            file: None,
            was_rebuilt: false,
            analysis: Mutex::default(),
            pending: Pending::default(),
        })
    }

    /// Whether this start found the file damaged. All mail is read from the
    /// servers again then, and the user should know why.
    pub fn was_rebuilt(&self) -> bool {
        self.was_rebuilt
    }

    /// Looks at an error of this store. After damage, the next start puts the
    /// file aside.
    pub fn heed(&self, error: &MailError) {
        let MailError::Storage(error) = error else {
            return;
        };
        if let Some(file) = self.file.as_ref().filter(|_| is_damage(error)) {
            tracing::error!(%error, "the local mail is damaged");
            if let Err(error) = file.suspect() {
                tracing::warn!(%error, "the damage was not noted");
            }
        }
    }
}

/// One that writes, and two that read: for lists and for searches.
fn connect(path: &Path) -> rusqlite::Result<[Connection; 3]> {
    let writer = prepare(Connection::open(path)?)?;
    Ok([writer, read_only(path)?, read_only(path)?])
}

fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    connection.execute_batch(SETTINGS)?;
    connection.pragma_update(None, "query_only", true)?;
    Ok(connection)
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
