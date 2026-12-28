//! The write-ahead log of the SQLite files, for every store of Letter.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use rusqlite::{Connection, ErrorCode};

/// As long as SQLite itself waits for another program.
const PATIENCE: Duration = Duration::from_secs(5);

/// Turns on the write-ahead log. The file remembers it. When two programs do
/// this to a new file, SQLite refuses one of them without waiting.
pub fn keep_a_log(connection: &Connection) -> rusqlite::Result<()> {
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

/// Preparing a statement costs more than most of them do, and the library
/// remembers only sixteen.
pub fn remember_statements(connection: &Connection) {
    connection.set_prepared_statement_cache_capacity(96);
}
