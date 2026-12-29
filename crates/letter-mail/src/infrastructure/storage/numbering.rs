//! What happens when a server numbers a folder anew.

use rusqlite::params;

use super::{
    MailStore,
    changes::{Loss, lose},
};
use crate::domain::{error::MailError, folder::FolderId};

/// So many messages are dropped before other writers get their turn.
const DROPPED_AT_ONCE: usize = 500;

impl MailStore {
    /// Records the folder's UIDVALIDITY. When it changed, every stored UID is
    /// meaningless (RFC 3501, 2.3.1.1) and the folder is emptied for a resync.
    ///
    /// Messages whose place outlives the server stay until they are read again,
    /// so that nothing disappears from the user's view meanwhile.
    ///
    /// What was noted about the folder goes together with the numbers, or a
    /// program that ends here would take the empty folder for a complete one.
    /// The messages follow in portions, and the next call goes on with those
    /// that an interrupted one left.
    pub fn renew_uid_validity(&self, folder: FolderId, validity: u32) -> Result<(), MailError> {
        self.withdraw_numbers(folder, validity)?;
        while self.drop_renumbered(folder)? == DROPPED_AT_ONCE {}
        Ok(())
    }

    /// The folder's UIDVALIDITY when it was read last; 0 before that.
    pub(crate) fn uid_validity(&self, folder: FolderId) -> Result<u32, MailError> {
        Ok(self
            .reader()
            .prepare_cached("SELECT uid_validity FROM folders WHERE id = ?1")?
            .query_row([folder.0], |row| row.get(0))?)
    }

    fn withdraw_numbers(&self, folder: FolderId, validity: u32) -> Result<(), MailError> {
        let known = self.uid_validity(folder)?;
        if known == validity {
            return Ok(());
        }
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let is_changed = transaction.execute(
            "UPDATE folders SET uid_validity = ?2, remote_total = 0, remote_unseen = 0,
                 uid_next = 0, modseq = 0, compared_at = NULL, synced = 0, without_text = 0
             WHERE id = ?1 AND uid_validity <> ?2",
            params![folder.0, validity],
        )?;
        if is_changed > 0 {
            transaction.execute(
                "UPDATE messages SET uid = NULL, is_renumbered = 1
                 WHERE folder = ?1 AND uid IS NOT NULL",
                [folder.0],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Returns how many messages it looked at.
    fn drop_renumbered(&self, folder: FolderId) -> Result<usize, MailError> {
        let find = "SELECT id FROM messages WHERE folder = ?1 AND is_renumbered = 1 LIMIT ?2";
        let find_in = |connection: &rusqlite::Connection| -> rusqlite::Result<Vec<i64>> {
            connection
                .prepare_cached(find)?
                .query_map(params![folder.0, DROPPED_AT_ONCE as i64], |row| row.get(0))?
                .collect()
        };
        // Nearly always there are none, and then nobody waits for the writer.
        if find_in(&self.reader())?.is_empty() {
            return Ok(0);
        }
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let ids = find_in(&transaction)?;
        for id in &ids {
            lose(&transaction, *id, Loss::Renumbered)?;
        }
        transaction.commit()?;
        Ok(ids.len())
    }
}
