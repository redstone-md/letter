mod counts;
mod coverage;
mod facts;
mod folders;
mod html;
mod messages;
mod places;
mod queries;
mod rows;
mod sources;

use std::{
    fs,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::Connection;

use crate::domain::error::MailError;

const SCHEMA: &str = include_str!("schema.sql");
const SCHEMA_VERSION: i64 = 4;
/// The store is a copy of the server, so an old one is downloaded again.
const RESET: &str = "
    DROP TABLE IF EXISTS messages_text;
    DROP TABLE IF EXISTS facts;
    DROP TABLE IF EXISTS message_content;
    DROP TABLE IF EXISTS sources;
    DROP TABLE IF EXISTS inline_images;
    DROP TABLE IF EXISTS message_html;
    DROP TABLE IF EXISTS messages;
    DROP TABLE IF EXISTS folders;";

/// The local copy of all mail, in one SQLite database.
///
/// Methods are grouped by concern in the sibling modules: folders and their
/// coverage, message writes, places, facts and list queries. Methods block for
/// the time of a query; none of them waits for the network.
#[derive(Debug)]
pub struct MailStore {
    connection: Mutex<Connection>,
}

impl MailStore {
    pub fn open(path: &Path) -> Result<Self, MailError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(MailError::Directory)?;
        }
        Self::prepare(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self, MailError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self, MailError> {
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < SCHEMA_VERSION {
            let transaction = connection.transaction()?;
            if version > 0 {
                transaction.execute_batch(RESET)?;
            }
            transaction.execute_batch(SCHEMA)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
        }
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        // SQLite rolls back an interrupted statement, so the data stays valid.
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
