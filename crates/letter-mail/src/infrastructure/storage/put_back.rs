//! Mail that comes back from a copy outside of this file.
//!
//! This file may be built anew, because the servers have everything in it. Mail
//! that a server has deleted since is the exception, and nobody knows which one
//! that is before the server was read again. So the kept copies come back
//! first, and the server's copies are joined to them when they arrive.

use letter_accounts::AccountId;
use letter_core::MessageKey;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    derived::now,
    folders::account_number,
    messages::Copy,
    rows::{role_code, stamp_of},
};
use crate::domain::{
    error::MailError,
    folder::{FolderId, FolderRole},
    message::{IncomingMessage, MessageState, ReadStage},
};

/// `lost_at` of a message while the server was not asked for it.
pub(super) const NOT_ASKED: i64 = 0;
/// `application_id` of a file that has what was kept elsewhere.
pub(super) const COMPLETE: i64 = 1;

impl MailStore {
    /// Whether this file was made anew and lacks what is kept elsewhere.
    pub fn lacks_kept_mail(&self) -> Result<bool, MailError> {
        let mark: i64 = self
            .reader()
            .query_row("PRAGMA application_id", [], |row| row.get(0))?;
        Ok(mark != COMPLETE)
    }

    /// Everything that is kept elsewhere is here.
    pub fn has_kept_mail(&self) -> Result<(), MailError> {
        self.writer()
            .pragma_update(None, "application_id", COMPLETE)?;
        Ok(())
    }

    /// Stores a message from its kept source, unless a copy of it is here. It
    /// stands in the inbox, unread and without a UID, until the server's copy
    /// turns up in whatever folder.
    pub fn put_back(
        &self,
        key: &MessageKey,
        message: &IncomingMessage,
        stage: ReadStage,
    ) -> Result<bool, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let account = account_number(&transaction, key.account())?;
        let is_here = transaction
            .prepare_cached("SELECT 1 FROM messages WHERE account = ?1 AND stamp = ?2")?
            .exists(params![account, stamp_of(key)])?;
        if is_here {
            return Ok(false);
        }
        let state = MessageState {
            stage,
            ..MessageState::default()
        };
        let inbox = inbox_of(&transaction, account)?;
        let copy = Copy::new(&transaction, key, inbox, message, state)?;
        let id = copy.store(&transaction, key.account(), message)?;
        transaction
            .prepare_cached("UPDATE messages SET lost_at = ?2 WHERE id = ?1")?
            .execute([id, NOT_ASKED])?;
        transaction.commit()?;
        Ok(true)
    }

    /// The server was read completely, so it no longer has what was put back
    /// and did not turn up. Returns how many messages that are.
    pub fn confirm_losses(&self, account: &AccountId) -> Result<usize, MailError> {
        let confirmed = self
            .writer()
            .prepare_cached(
                "UPDATE messages SET lost_at = ?2 WHERE uid IS NULL AND lost_at = ?3
                     AND folder IN (SELECT f.id FROM folders f
                         JOIN accounts a ON a.id = f.account WHERE a.address = ?1)",
            )?
            .execute(params![account.as_str(), now(), NOT_ASKED])?;
        Ok(confirmed)
    }
}

/// The first reading gives the folder its true name.
fn inbox_of(connection: &Connection, account: i64) -> rusqlite::Result<FolderId> {
    let role = role_code(FolderRole::Inbox);
    let known = connection
        .prepare_cached("SELECT id FROM folders WHERE account = ?1 AND role = ?2 LIMIT 1")?
        .query_row([account, role], |row| row.get(0))
        .optional()?;
    let id = match known {
        Some(id) => id,
        None => connection.query_row(
            "INSERT INTO folders (account, remote_name, display_name, role)
             VALUES (?1, 'INBOX', 'INBOX', ?2) RETURNING id",
            [account, role],
            |row| row.get(0),
        )?,
    };
    Ok(FolderId(id))
}
