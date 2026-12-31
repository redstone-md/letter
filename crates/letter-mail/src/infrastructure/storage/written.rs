//! The texts of mail, to learn from them how words are written.

use letter_core::Place;
use rusqlite::params;

use super::{MailStore, contents::body_from, rows::role_code};
use crate::domain::{error::MailError, folder::FolderRole, message::MessageId};

impl MailStore {
    /// The newest texts older than `before`, the newest first. No spam, no
    /// drafts, nothing thrown away, and each mail once.
    pub fn written_texts(
        &self,
        before: Option<MessageId>,
        limit: usize,
    ) -> Result<Vec<(MessageId, String)>, MailError> {
        let connection = self.searcher();
        let mut texts = connection.prepare_cached(
            "SELECT x.id AS number, c.* FROM messages x INDEXED BY messages_searched
                 CROSS JOIN contents c ON c.message = x.id
             WHERE x.id < ?1 AND x.shown = 1 AND x.place <> ?2 AND x.role NOT IN (?3, ?4, ?5)
             ORDER BY x.id DESC LIMIT ?6",
        )?;
        let unwanted = [FolderRole::Drafts, FolderRole::Spam, FolderRole::Trash].map(role_code);
        let rows = texts.query_map(
            params![
                before.map_or(i64::MAX, |id| id.0),
                Place::Spam.code(),
                unwanted[0],
                unwanted[1],
                unwanted[2],
                limit as i64
            ],
            |row| Ok((MessageId(row.get("number")?), body_from(row)?)),
        )?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
