mod changes;
mod contents;
mod conversations;
mod counts;
mod coverage;
mod data_file;
mod facts;
mod folders;
mod html;
mod ids;
mod log;
mod messages;
mod news;
mod numbering;
mod opening;
mod own_mail;
mod packing;
mod places;
mod queries;
mod rows;
mod search;
mod signatures;
mod sources;

pub use data_file::{DataFile, is_damage};
pub use log::keep_a_log;

pub(crate) use messages::Novelty;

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
    /// `None` in memory.
    file: Option<DataFile>,
    was_rebuilt: bool,
    /// Held while one message goes through the analysis.
    analysis: Mutex<()>,
}

impl MailStore {
    fn writer(&self) -> MutexGuard<'_, Connection> {
        lock(&self.writer)
    }

    /// Messages are analysed one after another. Two readings of one message, or
    /// two messages of one conversation, would not see what the other found.
    pub(crate) fn analysis_turn(&self) -> MutexGuard<'_, ()> {
        self.analysis.lock().unwrap_or_else(PoisonError::into_inner)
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
