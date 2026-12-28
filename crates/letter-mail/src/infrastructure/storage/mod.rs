mod changes;
mod contents;
mod conversations;
mod counts;
mod coverage;
mod facts;
mod folders;
mod html;
mod ids;
mod log;
mod messages;
mod opening;
mod packing;
mod places;
mod queries;
mod rows;
mod search;
mod sources;

pub use log::keep_a_log;

use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::Connection;

/// The local copy of all mail, in one SQLite database.
///
/// Methods are grouped by concern in the sibling modules: folders and their
/// coverage, message writes, places, facts, counts, conversations, search and
/// lists. Methods block for the time of a query; none of them waits for the
/// network.
#[derive(Debug)]
pub struct MailStore {
    writer: Mutex<Connection>,
    /// Lists do not wait for a synchronisation that writes. A database in
    /// memory belongs to one connection, so it has none.
    reader: Option<Mutex<Connection>>,
}

impl MailStore {
    fn writer(&self) -> MutexGuard<'_, Connection> {
        lock(&self.writer)
    }

    /// For methods that change nothing.
    fn reader(&self) -> MutexGuard<'_, Connection> {
        lock(self.reader.as_ref().unwrap_or(&self.writer))
    }
}

fn lock(connection: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    // SQLite rolls back an interrupted statement, so the data stays valid.
    connection.lock().unwrap_or_else(PoisonError::into_inner)
}
