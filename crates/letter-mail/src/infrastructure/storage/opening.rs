use std::{fs, path::Path, sync::Mutex};

use rusqlite::{Connection, TransactionBehavior};
use tokio::sync::{Notify, Semaphore};

use super::{
    HISTORY_TURNS, MailStore,
    data_file::{DataFile, is_damage},
    log::{keep_a_log, remember_statements},
    pending::Pending,
    put_back::COMPLETE,
};
use crate::{domain::error::MailError, infrastructure::one_thread::OneThread};

const SCHEMA: &str = include_str!("schema.sql");
const TRIGGERS: &str = include_str!("triggers.sql");
/// Tables that came with version 13.
const LATER_PARTS: &str = include_str!("later_parts.sql");
/// The mail whose letters version 14 looks at again.
const LETTERS: &str = include_str!("letters.sql");
const SCHEMA_VERSION: i64 = 14;
/// These layouts only lack `LETTERS`, or `LATER_PARTS` too, so their mail can
/// stay.
const WITHOUT_LETTERS: i64 = 13;
const WITHOUT_LATER_PARTS: i64 = 12;
/// The cache is for the connection that writes: a transaction that does not fit is
/// written twice. The log grows
/// to 64 MB before it is written into the file, so that a page which changes
/// again and again is written there once.
const SETTINGS: &str = "
    PRAGMA synchronous = NORMAL;
    PRAGMA foreign_keys = ON;
    PRAGMA busy_timeout = 5000;
    PRAGMA cache_size = -16000;
    PRAGMA temp_store = MEMORY;
    PRAGMA wal_autocheckpoint = 8000;
    PRAGMA journal_size_limit = 67108864;";

/// In KiB, as a negative number. The system caches the file as well, and gives
/// that memory away when somebody needs it.
const READER_CACHE: i64 = -4000;

/// A damaged file is kept under this ending, the last one only.
pub(super) const DAMAGED: &str = ".damaged";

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
        let [writer, reader, lister, searcher] = match opened {
            Some(connections) => connections,
            None => {
                file.put_aside(DAMAGED).map_err(MailError::Directory)?;
                connect(path)?
            }
        };
        Ok(Self {
            writer: Mutex::new(writer),
            reader: Some(Mutex::new(reader)),
            lister: Some(Mutex::new(lister)),
            searcher: Some(Mutex::new(searcher)),
            file: Some(file),
            was_rebuilt,
            damage: Notify::new(),
            analysis: Mutex::default(),
            judging: OneThread::default(),
            history: Semaphore::new(HISTORY_TURNS),
            pending: Pending::default(),
        })
    }

    pub fn in_memory() -> Result<Self, MailError> {
        Ok(Self {
            writer: Mutex::new(prepare(Connection::open_in_memory()?)?),
            reader: None,
            lister: None,
            searcher: None,
            file: None,
            was_rebuilt: false,
            damage: Notify::new(),
            analysis: Mutex::default(),
            judging: OneThread::default(),
            history: Semaphore::new(HISTORY_TURNS),
            pending: Pending::default(),
        })
    }

    /// Whether this start found the file damaged. All mail is read from the
    /// servers again then, and the user should know why.
    pub fn was_rebuilt(&self) -> bool {
        self.was_rebuilt
    }
}

/// One that writes, and three that read: for all work, for lists and for searches.
pub(super) fn connect(path: &Path) -> rusqlite::Result<[Connection; 4]> {
    let writer = prepare(Connection::open(path)?)?;
    Ok([writer, read_only(path)?, read_only(path)?, read_only(path)?])
}

fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    connection.execute_batch(SETTINGS)?;
    connection.pragma_update(None, "cache_size", READER_CACHE)?;
    remember_statements(&connection);
    connection.pragma_update(None, "query_only", true)?;
    Ok(connection)
}

fn prepare(mut connection: Connection) -> rusqlite::Result<Connection> {
    // It counts only before the first table and is ignored afterwards.
    connection.pragma_update(None, "page_size", 8192)?;
    connection.execute_batch(SETTINGS)?;
    remember_statements(&connection);
    keep_a_log(&connection)?;
    // Tables of an older layout refer to each other in an unknown order.
    connection.pragma_update(None, "foreign_keys", false)?;
    // The window and the server for other programs may start together.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        if ![WITHOUT_LATER_PARTS, WITHOUT_LETTERS].contains(&version) {
            // The store is a copy of the server, so any other layout, older or
            // newer, is downloaded again.
            drop_everything(&transaction)?;
            transaction.pragma_update(None, "application_id", 0)?;
            transaction.execute_batch(SCHEMA)?;
            transaction.execute_batch(TRIGGERS)?;
        }
        if version != WITHOUT_LETTERS {
            transaction.execute_batch(LATER_PARTS)?;
        }
        transaction.execute_batch(LETTERS)?;
        if version == WITHOUT_LATER_PARTS {
            // Its mail stays, so it lacks nothing that is kept elsewhere.
            transaction.pragma_update(None, "application_id", COMPLETE)?;
        }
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
