use std::collections::HashSet;

use letter_core::MessageContent;
use rusqlite::{OptionalExtension, params};

use super::{
    MailStore,
    derived::rfc_hash,
    rows::{date_from, key_from, stamp_of},
};
use crate::domain::{
    error::MailError,
    folder::FolderRole,
    message::{Message, MessageId, PendingMessage, ReadStage, ThreadMember},
};

/// Monitors answer their first notice for years, and every message of such a
/// thread is analysed. So many on each side, and as many of the user's own,
/// show whether something was answered.
const NEAREST_MEMBERS: i64 = 500;

impl MailStore {
    /// Everything the analysis needs to know about a stored message. The result
    /// counts for every copy, so the content comes from the one that was read
    /// furthest. Of a very long thread, only the messages near this one and the
    /// nearest that the user wrote are named.
    pub fn pending(&self, id: MessageId) -> Result<PendingMessage, MailError> {
        let mut message = self.message(id)?;
        let (fullest, stage) = self.fullest_copy(id)?;
        message.state.stage = stage;
        let content = self.content(fullest)?;
        let signatures = self.signatures(fullest)?;
        let role = self
            .folder(message.folder)?
            .map_or(FolderRole::Other, |folder| folder.role);
        let thread = self.thread_members(&message, &content)?;
        Ok(PendingMessage {
            id,
            key: message.key,
            folder: message.folder,
            role,
            outgoing: message.outgoing,
            state: message.state,
            arrival: message.arrival,
            content,
            thread,
            raw: None,
            signatures,
        })
    }

    fn fullest_copy(&self, id: MessageId) -> Result<(MessageId, ReadStage), MailError> {
        self.reader()
            .prepare_cached(
                "SELECT id, stage FROM messages
                 WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)
                 ORDER BY stage DESC, id = ?1 DESC LIMIT 1",
            )?
            .query_row([id.0], |row| {
                Ok((MessageId(row.get(0)?), ReadStage::from_code(row.get(1)?)))
            })
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    fn thread_members(
        &self,
        message: &Message,
        content: &MessageContent,
    ) -> Result<Vec<ThreadMember>, MailError> {
        let ancestors: HashSet<i64> = content
            .in_reply_to
            .iter()
            .chain(&content.references)
            .map(|name| rfc_hash(name))
            .collect();
        let key = &message.key;
        let connection = self.reader();
        // A draft is no part of what was said. The plus sign keeps SQLite from
        // walking the whole account by stamp.
        let near = ["", "AND x.outgoing = 1"]
            .map(|whose| {
                format!(
                    "SELECT * FROM (SELECT x.id FROM messages x WHERE x.thread = ?1 {whose}
                         AND x.id < ?4 AND +x.account = a.id ORDER BY x.id DESC LIMIT ?5)
                     UNION SELECT * FROM (SELECT x.id FROM messages x WHERE x.thread = ?1 {whose}
                         AND x.id > ?4 AND +x.account = a.id ORDER BY x.id LIMIT ?5)"
                )
            })
            .join(" UNION ");
        let mut statement = connection.prepare_cached(&format!(
            "SELECT m.stamp, m.outgoing, m.sent_at, m.rfc_hash, MIN(m.id)
             FROM accounts a CROSS JOIN messages m ON m.id IN ({near})
             WHERE a.address = ?2 AND m.stamp <> ?3 AND m.role <> 2
             GROUP BY +m.stamp ORDER BY m.sent_at, m.id"
        ))?;
        let members = statement
            .query_map(
                params![
                    message.thread_key.parse::<i64>().ok(),
                    key.account().as_str(),
                    stamp_of(key),
                    message.id.0,
                    NEAREST_MEMBERS,
                ],
                |row| {
                    Ok(ThreadMember {
                        key: key_from(key.account().as_str(), &row.get::<_, String>(0)?)?,
                        outgoing: row.get(1)?,
                        sent_at: date_from(row.get(2)?),
                        is_ancestor: ancestors.contains(&row.get(3)?),
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(members)
    }
}
