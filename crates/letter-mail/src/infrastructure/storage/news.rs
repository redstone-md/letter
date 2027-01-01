//! Which messages are news, and whether their alerts went out.

use rusqlite::{OptionalExtension, params};

use super::MailStore;
use crate::domain::{error::MailError, folder::FolderId, message::MessageId, placement::Origin};

/// The plus keeps SQLite from the index of all numbers, which it would walk from
/// one end to the other for each folder and each pass.
const STAND_INS: &str = "SELECT uid FROM messages WHERE folder = ?1 AND is_stand_in = 1
    AND +uid IS NOT NULL ORDER BY uid";

impl MailStore {
    /// Messages that arrived as news and were analysed, but whose alerts may
    /// not have gone out because the program ended in between; oldest first.
    /// `Placer` brings them to their end.
    pub fn unannounced(&self, limit: usize) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT id FROM messages WHERE is_news = 1 AND is_announced = 0 AND analysis = 1
             ORDER BY id LIMIT ?1",
            params![limit as i64],
        )
    }

    /// Why this message would be placed now, as far as the store remembers. An
    /// alert that did not go out makes it new, whoever asks.
    pub fn origin_of(&self, id: MessageId) -> Result<Origin, MailError> {
        let (is_due, was_placed): (bool, bool) = self
            .reader()
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM messages o WHERE o.account = m.account
                     AND o.stamp = m.stamp AND o.is_news = 1 AND o.is_announced = 0),
                     rule_version > 0
                 FROM messages m WHERE id = ?1",
            )?
            .query_row([id.0], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))?;
        Ok(match (is_due, was_placed) {
            (true, _) => Origin::New,
            (false, true) => Origin::Again,
            (false, false) => Origin::History,
        })
    }

    /// The alerts of this message went out, or none were due.
    pub(crate) fn mark_announced(&self, id: MessageId) -> Result<(), MailError> {
        self.writer()
            .prepare_cached(
                "UPDATE messages SET is_announced = 1 WHERE is_news = 1 AND is_announced = 0
                 AND (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)",
            )?
            .execute([id.0])?;
        Ok(())
    }

    /// UIDs of messages that the server listed and could not deliver.
    pub(crate) fn stand_ins(&self, folder: FolderId) -> Result<Vec<u32>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(STAND_INS)?;
        let uids = statement
            .query_map([folder.0], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(uids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_ins_are_found_without_walking_all_mail() {
        let store = MailStore::in_memory().unwrap();
        let connection = store.reader();
        let plan: String = connection
            .query_row(&format!("EXPLAIN QUERY PLAN {STAND_INS}"), [1], |row| {
                row.get("detail")
            })
            .unwrap();
        assert!(plan.contains("messages_stand_ins"), "{plan}");
    }
}
