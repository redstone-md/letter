//! What tells this computer from others that write into the same folder.

use crate::{error::WorkError, store::WorkStore};

const COMPUTER: &str = "computer";

impl WorkStore {
    /// Six characters made up once. They say nothing about the computer, for
    /// others may see the names of the copies.
    pub(crate) fn computer(&self) -> Result<String, WorkError> {
        let writer = self.writer.lock();
        let work = writer.borrow();
        work.execute(
            "INSERT INTO meta(name, value) SELECT ?1, lower(hex(randomblob(3)))
             WHERE NOT EXISTS (SELECT 1 FROM meta WHERE name = ?1)",
            [COMPUTER],
        )?;
        let mark = "SELECT value FROM meta WHERE name = ?1";
        Ok(work.query_row(mark, [COMPUTER], |row| row.get(0))?)
    }
}
