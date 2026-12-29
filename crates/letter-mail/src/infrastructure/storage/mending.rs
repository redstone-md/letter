//! Damage that shows while the program runs.

use rusqlite::Connection;

use super::{
    MailStore,
    data_file::is_damage,
    lock,
    opening::{DAMAGED, connect},
};
use crate::domain::error::MailError;

impl MailStore {
    /// Looks at an error of this store. After damage `damaged` ends, and
    /// `mend` or the next start puts the file aside.
    pub fn heed(&self, error: &MailError) {
        let MailError::Storage(error) = error else {
            return;
        };
        if let Some(file) = self.file.as_ref().filter(|_| is_damage(error)) {
            tracing::error!(%error, "the local mail is damaged");
            if let Err(error) = file.suspect() {
                tracing::warn!(%error, "the damage was not noted");
            }
            self.damage.notify_one();
        }
    }

    /// Ends when `mend` has something to do.
    pub async fn damaged(&self) {
        self.damage.notified().await;
    }

    /// Puts a damaged file aside and goes on with an empty one. True when it
    /// did: every number of a message or a folder is worth nothing then, and
    /// all mail has to be read from the servers again.
    pub fn mend(&self) -> Result<bool, MailError> {
        let Some(file) = &self.file else {
            return Ok(false);
        };
        // Whoever has a message in hand finishes with it first.
        let _analysis = self.analysis_turn();
        let mut writer = self.writer();
        let readers = [&self.reader, &self.lister, &self.searcher]
            .into_iter()
            .flatten();
        let mut readers: Vec<_> = readers.map(lock).collect();
        let _turn = file.turn().map_err(MailError::Directory)?;
        if !file.is_suspect() {
            return Ok(false);
        }
        // Closed first: some systems do not move a file that is open.
        *writer = Connection::open_in_memory()?;
        for reader in &mut readers {
            **reader = Connection::open_in_memory()?;
        }
        file.put_aside(DAMAGED).map_err(MailError::Directory)?;
        let [new_writer, new_readers @ ..] = connect(&file.beside("")).inspect_err(|_| {
            // Without room for a new file this is tried again later.
            if let Err(error) = file.suspect() {
                tracing::warn!(%error, "the damage was not noted");
            }
        })?;
        *writer = new_writer;
        for (reader, new) in readers.iter_mut().zip(new_readers) {
            **reader = new;
        }
        self.forget_held();
        tracing::warn!("the local mail was put aside and is read again");
        Ok(true)
    }
}
