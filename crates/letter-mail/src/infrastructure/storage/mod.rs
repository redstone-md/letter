mod adopting;
mod ahead;
mod analyses;
mod bulk_senders;
mod case_mail;
mod changes;
mod contents;
mod conversations;
mod correspondents;
mod counts;
mod coverage;
mod data_file;
mod derived;
mod documents;
mod facts;
mod folders;
mod html;
mod ids;
mod later_parts;
mod letters;
mod listing;
mod log;
mod meetings;
mod mending;
mod messages;
mod news;
mod numbering;
mod opening;
mod outlines;
mod own_mail;
mod packing;
mod pending;
mod places;
mod put_back;
mod queries;
mod rows;
mod search;
mod signatures;
mod sources;
mod standing;
mod written;

pub use data_file::{DataFile, is_damage, is_disk_full};
pub use log::{keep_a_log, remember_statements};

pub(crate) use ahead::{Marks, Spot, Travel};
pub(crate) use messages::Novelty;
pub(crate) use pending::{Heard, Hold};
pub(crate) use sources::Whole;
pub(crate) use standing::Standing;

use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::Connection;
use tokio::sync::{AcquireError, Notify, Semaphore, SemaphorePermit};

use super::one_thread::OneThread;

/// One is judged, the next one is ready, and one is on its way.
const HISTORY_TURNS: usize = 3;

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
    /// The rows of a list and the mail that is opened do not wait for a long
    /// count either.
    lister: Option<Mutex<Connection>>,
    /// A search that finds nothing looks at everything, and lists do not wait
    /// for it either.
    searcher: Option<Mutex<Connection>>,
    /// `None` in memory.
    file: Option<DataFile>,
    was_rebuilt: bool,
    /// Damage was seen since the file was opened.
    damage: Notify,
    /// Held while one message goes through the analysis.
    analysis: Mutex<()>,
    /// Does all of the analysis.
    judging: OneThread,
    /// How many accounts may bring old mail at the same time.
    history: Semaphore,
    /// Changes that are made here and not yet on the server.
    pending: pending::Pending,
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

    /// Hold it while a batch of old mail is fetched and judged. The batches of
    /// all accounts would lie in the memory otherwise, waiting for one judge.
    pub(crate) async fn history_turn(&self) -> Result<SemaphorePermit<'_>, AcquireError> {
        self.history.acquire().await
    }

    pub(crate) fn judging(&self) -> &OneThread {
        &self.judging
    }

    /// Does something between two analyses, on the thread that does them. What
    /// they left behind there can only be given back from there.
    pub fn between_analyses<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        self.judging.run(true, work)
    }

    /// Differs from an earlier number when something was written since. It
    /// costs nothing, so whoever would read a lot asks first.
    pub fn change_mark(&self) -> Result<i64, crate::MailError> {
        let mark = self.reader().query_row(CHANGE_MARK, [], |row| row.get(0))?;
        Ok(mark)
    }

    /// Gives the memory of the cache back. The next queries fill it again.
    pub fn shrink(&self) -> Result<(), crate::MailError> {
        let readers = [&self.reader, &self.lister, &self.searcher];
        let readers = readers.into_iter().filter_map(Option::as_ref);
        for connection in readers.chain([&self.writer]) {
            lock(connection).execute_batch("PRAGMA shrink_memory")?;
        }
        Ok(())
    }

    /// For methods that change nothing.
    fn reader(&self) -> MutexGuard<'_, Connection> {
        lock(self.reader.as_ref().unwrap_or(&self.writer))
    }

    /// For what the screen waits for. Every query here has to be short.
    fn lister(&self) -> MutexGuard<'_, Connection> {
        lock(self.lister.as_ref().unwrap_or(&self.writer))
    }

    /// For methods that find messages.
    fn searcher(&self) -> MutexGuard<'_, Connection> {
        lock(self.searcher.as_ref().unwrap_or(&self.writer))
    }
}

/// Counts what other connections wrote, and in memory what this one did.
pub const CHANGE_MARK: &str = "SELECT data_version + total_changes() FROM pragma_data_version";

fn lock(connection: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    // SQLite rolls back an interrupted statement, so the data stays valid.
    connection.lock().unwrap_or_else(PoisonError::into_inner)
}
