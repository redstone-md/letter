//! Changes that are made here before the server hears of them, and what
//! becomes of them when it has answered. Every method does all or nothing.

use letter_core::MessageKey;
use rusqlite::{CachedStatement, Connection, OptionalExtension, params};

use super::{MailStore, rows::stamp_of};
use crate::domain::{error::MailError, folder::FolderId};

/// Which copy of a message in a folder is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The one with this UID, else the one that waits for its UID.
    Numbered(u32),
    /// The one that was moved here and has no UID yet.
    Waiting,
    /// That one, else any.
    Any,
}

/// Flags to be set; `None` leaves one as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Marks {
    pub seen: Option<bool>,
    pub flagged: Option<bool>,
}

impl Marks {
    /// Seen and flagged as the server told them.
    pub fn both((seen, flagged): (bool, bool)) -> Self {
        Self {
            seen: Some(seen),
            flagged: Some(flagged),
        }
    }
}

/// A message on its way to another folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Travel {
    pub key: MessageKey,
    pub spot: Spot,
    /// Its UID where it goes, when it is known.
    pub uid: Option<u32>,
}

impl MailStore {
    /// Copies at Gmail share their flags, so there all of them change.
    pub(crate) fn mark(
        &self,
        folder: FolderId,
        changes: &[(MessageKey, Spot, Marks)],
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        {
            let rows = Rows::new(&transaction, folder)?;
            let set = "UPDATE messages SET seen = COALESCE(?1, seen),
                flagged = COALESCE(?2, flagged)";
            let mut one = transaction.prepare_cached(&format!("{set} WHERE id = ?3"))?;
            let mut all =
                transaction.prepare_cached(&format!("{set} WHERE account = ?3 AND stamp = ?4"))?;
            for (key, spot, marks) in changes {
                if key.gmail_id().is_some() {
                    all.execute(params![
                        marks.seen,
                        marks.flagged,
                        rows.account,
                        stamp_of(key)
                    ])?;
                } else if let Some(id) = rows.find(key, *spot)? {
                    one.execute(params![marks.seen, marks.flagged, id])?;
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Moves the copies of `from`. One whose UID the target has already gives
    /// way to the copy that stands there.
    pub(crate) fn relocate(
        &self,
        from: FolderId,
        to: FolderId,
        travels: &[Travel],
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        {
            let rows = Rows::new(&transaction, from)?;
            let mut go = transaction.prepare_cached(
                "UPDATE messages SET folder = ?2, uid = ?3, is_renumbered = 0,
                     role = (SELECT role FROM folders WHERE id = ?2) WHERE id = ?1",
            )?;
            for travel in travels {
                let Some(id) = rows.find(&travel.key, travel.spot)? else {
                    continue;
                };
                if !gives_way(&transaction, id, to, travel.uid)? {
                    go.execute(params![id, to.0, travel.uid])?;
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Gives messages that were moved into a folder the UIDs that the server
    /// told. Under another numbering they mean nothing here; the next
    /// synchronisation finds the messages then.
    pub(crate) fn number(
        &self,
        folder: FolderId,
        uid_validity: u32,
        numbers: &[(MessageKey, u32)],
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let known: u32 = transaction
            .prepare_cached("SELECT uid_validity FROM folders WHERE id = ?1")?
            .query_row([folder.0], |row| row.get(0))?;
        if known == 0 {
            // Nobody has read the folder yet, so no number here can be wrong.
            transaction.execute(
                "UPDATE folders SET uid_validity = ?2 WHERE id = ?1",
                params![folder.0, uid_validity],
            )?;
        } else if known != uid_validity {
            return Ok(());
        }
        {
            let rows = Rows::new(&transaction, folder)?;
            let mut set =
                transaction.prepare_cached("UPDATE messages SET uid = ?2 WHERE id = ?1")?;
            for (key, uid) in numbers {
                if let Some(id) = rows.find(key, Spot::Waiting)?
                    && !gives_way(&transaction, id, folder, Some(*uid))?
                {
                    set.execute(params![id, uid])?;
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Forgets the copies of a folder.
    pub(crate) fn remove(
        &self,
        folder: FolderId,
        messages: &[(MessageKey, Spot)],
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        {
            let rows = Rows::new(&transaction, folder)?;
            let mut delete = transaction.prepare_cached(DELETE)?;
            for (key, spot) in messages {
                if let Some(id) = rows.find(key, *spot)? {
                    delete.execute([id])?;
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Forgets the server's copies outside this folder: at Gmail, a message in
    /// the trash or in spam stands nowhere else.
    pub(crate) fn keep_only_in(
        &self,
        folder: FolderId,
        keys: &[MessageKey],
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        {
            let rows = Rows::new(&transaction, folder)?;
            let mut delete = transaction.prepare_cached(
                "DELETE FROM messages WHERE account = ?1 AND stamp = ?2 AND folder <> ?3
                     AND uid IS NOT NULL",
            )?;
            for key in keys {
                delete.execute(params![rows.account, stamp_of(key), folder.0])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }
}

const DELETE: &str = "DELETE FROM messages WHERE id = ?1";

/// Finds the copies of one folder.
struct Rows<'a> {
    folder: FolderId,
    account: i64,
    numbered: std::cell::RefCell<CachedStatement<'a>>,
    others: std::cell::RefCell<CachedStatement<'a>>,
}

impl<'a> Rows<'a> {
    fn new(connection: &'a Connection, folder: FolderId) -> rusqlite::Result<Self> {
        Ok(Self {
            folder,
            account: connection
                .prepare_cached("SELECT account FROM folders WHERE id = ?1")?
                .query_row([folder.0], |row| row.get(0))?,
            numbered: connection
                .prepare_cached(
                    "SELECT id FROM messages WHERE folder = ?1 AND uid = ?2 AND stamp = ?3",
                )?
                .into(),
            others: connection
                .prepare_cached(
                    "SELECT id FROM messages WHERE account = ?1 AND stamp = ?2 AND folder = ?3
                         AND (uid IS NULL OR ?4) ORDER BY uid IS NOT NULL, id DESC LIMIT 1",
                )?
                .into(),
        })
    }

    fn find(&self, key: &MessageKey, spot: Spot) -> rusqlite::Result<Option<i64>> {
        let stamp = stamp_of(key);
        if let Spot::Numbered(uid) = spot {
            let found = self
                .numbered
                .borrow_mut()
                .query_row(params![self.folder.0, uid, stamp], |row| row.get(0))
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }
        self.others
            .borrow_mut()
            .query_row(
                params![self.account, stamp, self.folder.0, spot == Spot::Any],
                |row| row.get(0),
            )
            .optional()
    }
}

/// Deletes a copy when the server's copy with this UID is here already.
fn gives_way(
    connection: &Connection,
    id: i64,
    folder: FolderId,
    uid: Option<u32>,
) -> rusqlite::Result<bool> {
    let stands = connection
        .prepare_cached("SELECT 1 FROM messages WHERE folder = ?1 AND uid = ?2 AND id <> ?3")?
        .exists(params![folder.0, uid, id])?;
    if stands {
        connection.prepare_cached(DELETE)?.execute([id])?;
    }
    Ok(stands)
}
