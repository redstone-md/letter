//! Where messages stand, as jobs have to know it before they change them.

use std::collections::HashSet;

use letter_accounts::AccountId;
use letter_core::MessageKey;
use rusqlite::{OptionalExtension, Row, params};

use super::{
    MailStore,
    rows::{key_from, role_from_code, stamp_of},
};
use crate::domain::{
    error::MailError,
    folder::{FolderId, FolderRole},
    message::MessageId,
};

/// One copy of a message in its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Standing {
    pub id: MessageId,
    pub key: MessageKey,
    pub folder: FolderId,
    pub role: FolderRole,
    /// The name of the folder as the server spells it.
    pub folder_name: String,
    /// The numbering that `uid` belongs to.
    pub uid_validity: u32,
    pub uid: Option<u32>,
    pub seen: bool,
    pub flagged: bool,
    /// The server no longer has it.
    pub is_lost: bool,
}

const STANDINGS: &str = "SELECT m.id, a.address, m.stamp, m.folder, f.role, f.remote_name,
         f.uid_validity, m.uid, m.seen, m.flagged, m.lost_at IS NOT NULL
     FROM messages m CROSS JOIN accounts a ON a.id = m.account
     CROSS JOIN folders f ON f.id = m.folder";

impl MailStore {
    /// Each message once, in the order of `ids`. Those that no longer exist
    /// are left out.
    pub(crate) fn standings(&self, ids: &[MessageId]) -> Result<Vec<Standing>, MailError> {
        let connection = self.reader();
        let mut find = connection.prepare_cached(&format!("{STANDINGS} WHERE m.id = ?1"))?;
        let mut found = Vec::with_capacity(ids.len());
        let mut asked = HashSet::with_capacity(ids.len());
        for id in ids {
            if asked.insert(*id) {
                found.extend(find.query_row([id.0], standing).optional()?);
            }
        }
        Ok(found)
    }

    /// All copies of a message, oldest first.
    pub(crate) fn copies(&self, key: &MessageKey) -> Result<Vec<Standing>, MailError> {
        let connection = self.reader();
        let mut find = connection.prepare_cached(&format!(
            "{STANDINGS} WHERE m.account = (SELECT id FROM accounts WHERE address = ?1)
             AND m.stamp = ?2 ORDER BY m.id"
        ))?;
        let found = find
            .query_map(params![key.account().as_str(), stamp_of(key)], standing)?
            .collect::<Result<_, _>>()?;
        Ok(found)
    }

    /// The Message-ID that a stored message goes by.
    pub(crate) fn rfc_id(&self, key: &MessageKey) -> Result<Option<String>, MailError> {
        Ok(self
            .reader()
            .prepare_cached(
                "SELECT c.rfc_id FROM accounts a
                 CROSS JOIN messages m ON m.account = a.id AND m.stamp = ?2
                 CROSS JOIN contents c ON c.message = m.id
                 WHERE a.address = ?1 LIMIT 1",
            )?
            .query_row(params![key.account().as_str(), stamp_of(key)], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub(crate) fn folder_named(
        &self,
        account: &AccountId,
        remote_name: &str,
    ) -> Result<Option<(FolderId, FolderRole)>, MailError> {
        Ok(self
            .reader()
            .prepare_cached(
                "SELECT f.id, f.role FROM accounts a CROSS JOIN folders f ON f.account = a.id
                 WHERE a.address = ?1 AND f.remote_name = ?2",
            )?
            .query_row(params![account.as_str(), remote_name], |row| {
                Ok((FolderId(row.get(0)?), role_from_code(row.get(1)?)))
            })
            .optional()?)
    }
}

fn standing(row: &Row<'_>) -> rusqlite::Result<Standing> {
    Ok(Standing {
        id: MessageId(row.get(0)?),
        key: key_from(&row.get::<_, String>(1)?, &row.get::<_, String>(2)?)?,
        folder: FolderId(row.get(3)?),
        role: role_from_code(row.get(4)?),
        folder_name: row.get(5)?,
        uid_validity: row.get(6)?,
        uid: row.get(7)?,
        seen: row.get(8)?,
        flagged: row.get(9)?,
        is_lost: row.get(10)?,
    })
}
