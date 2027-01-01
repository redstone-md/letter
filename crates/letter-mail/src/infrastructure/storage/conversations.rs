use letter_accounts::AccountId;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    derived::rfc_hash,
    queries::{MESSAGE_COLUMNS, message_from_row},
    rows::{SUMMARY_COLUMNS, SUMMARY_TABLES, date_from},
};
use crate::domain::{
    conversation::{Chat, ConversationKeys},
    error::MailError,
    message::{IncomingMessage, Message},
};

/// Of the ids that a message names, so many from each end are remembered. The
/// root and the nearest parents are there, and a hostile header stays cheap.
const REMEMBERED_REFERENCES: usize = 32;

/// One copy of each message of a thread. Left to itself SQLite takes the index
/// that is in order already, and with it walks all mail of the account.
const IDS_OF_THREAD: &str = "
    SELECT MIN(x.id) FROM messages x INDEXED BY messages_by_thread
    WHERE x.thread = ?2 AND x.role NOT IN (2, 4, 5)
      AND x.account = (SELECT id FROM accounts WHERE address = ?1) GROUP BY x.stamp";

impl MailStore {
    /// Every message of a thread, oldest first, one copy of each.
    pub fn thread(&self, account: &AccountId, key: &str) -> Result<Vec<Message>, MailError> {
        // The key is a number that this store gave out.
        let thread = key.parse::<i64>().ok();
        self.conversation(IDS_OF_THREAD, params![account.as_str(), thread])
    }

    /// Every message of a chat, oldest first, one copy of each.
    pub fn chat(&self, account: &AccountId, key: &str) -> Result<Vec<Message>, MailError> {
        self.conversation(
            "SELECT MIN(x.id) FROM messages x
             WHERE x.role NOT IN (2, 4, 5) AND x.chat = (
                 SELECT c.id FROM chats c JOIN accounts o ON o.id = c.account
                 WHERE o.address = ?1 AND c.key = ?2) GROUP BY x.stamp",
            params![account.as_str(), key],
        )
    }

    /// The same message can sit in two folders, such as Inbox and Archive;
    /// `ids` names one copy of each.
    fn conversation(
        &self,
        ids: &str,
        parameters: impl rusqlite::Params,
    ) -> Result<Vec<Message>, MailError> {
        let connection = self.lister();
        let mut statement = connection.prepare_cached(&messages_of(ids))?;
        let messages = statement
            .query_map(parameters, message_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(messages)
    }

    /// The chats with the newest messages, newest first.
    pub fn chats(&self, account: Option<&AccountId>, limit: usize) -> Result<Vec<Chat>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT a.address, c.key, c.title,
                 CASE WHEN m.preview = '' THEN m.subject ELSE m.preview END,
                 m.sent_at, m.outgoing, c.unread
             FROM chats c CROSS JOIN messages m ON m.id = c.last
                 CROSS JOIN accounts a ON a.id = c.account
             WHERE c.id IN (
                 SELECT x.id FROM accounts o CROSS JOIN chats x INDEXED BY chats_by_date
                 WHERE (?1 IS NULL OR o.address = ?1) AND x.account = o.id
                   AND x.last IS NOT NULL AND x.last >= COALESCE((
                       SELECT y.last FROM chats y WHERE y.account = o.id AND y.last IS NOT NULL
                       ORDER BY y.last DESC LIMIT 1 OFFSET ?2 - 1), -(1 << 62))
                 ORDER BY x.last DESC LIMIT ?2)
             ORDER BY c.last DESC",
        )?;
        let chats = statement
            .query_map(
                params![account.map(AccountId::as_str), limit as i64],
                |row| {
                    Ok(Chat {
                        account: AccountId::from_address(&row.get::<_, String>(0)?),
                        key: row.get(1)?,
                        title: row.get(2)?,
                        preview: row.get(3)?,
                        last_at: date_from(row.get(4)?),
                        last_is_outgoing: row.get(5)?,
                        unread: row.get(6)?,
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(chats)
    }
}

/// Reads the messages that a query names, oldest first.
fn messages_of(ids: &str) -> String {
    format!(
        "SELECT {SUMMARY_COLUMNS}, {MESSAGE_COLUMNS} FROM {SUMMARY_TABLES}
         CROSS JOIN contents t ON t.message = m.id WHERE m.id IN ({ids}) ORDER BY m.id"
    )
}

/// Finds the chat of a message or opens it. The newest received message gives
/// the title, because its sender signed with a name; one from spam never does
/// while there is another.
pub(super) fn chat_of(
    connection: &Connection,
    account: i64,
    message: i64,
    role: i64,
    keys: &ConversationKeys,
) -> rusqlite::Result<i64> {
    // Ids stay below 2^61, so every weak title ranks under every good one.
    let is_weak = keys.outgoing || [2, 4, 5].contains(&role);
    let rank = if is_weak {
        message - (1 << 62)
    } else {
        message
    };
    connection
        .prepare_cached(
            "INSERT INTO chats (account, key, title, titled_by) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account, key) DO UPDATE SET
                 title = CASE WHEN excluded.titled_by > titled_by THEN excluded.title ELSE title END,
                 titled_by = MAX(titled_by, excluded.titled_by)
             RETURNING id",
        )?
        .query_row(
            params![account, keys.chat_key, keys.chat_title, rank],
            |row| row.get(0),
        )
}

/// Joins the thread of any message this one refers to, or starts its own, and
/// remembers every id it names for messages that are read later.
pub(super) fn thread_of(
    connection: &Connection,
    account: i64,
    message: &IncomingMessage,
) -> rusqlite::Result<i64> {
    let content = &message.content;
    let references = &content.references;
    let last = references.len().saturating_sub(REMEMBERED_REFERENCES);
    let mut names: Vec<i64> = content
        .in_reply_to
        .iter()
        .chain(references.iter().take(REMEMBERED_REFERENCES))
        .chain(references.iter().skip(last.max(REMEMBERED_REFERENCES)))
        .chain([&message.rfc_id])
        .map(|name| rfc_hash(name))
        .collect();
    names.dedup();

    let mut find = connection
        .prepare_cached("SELECT thread FROM thread_refs WHERE account = ?1 AND rfc_hash = ?2")?;
    let mut thread = None;
    for name in &names {
        thread = find
            .query_row(params![account, name], |row| row.get(0))
            .optional()?;
        if thread.is_some() {
            break;
        }
    }
    // The root's id is the key even before the root itself arrives.
    let root = references.first().or(content.in_reply_to.as_ref());
    let thread = thread.unwrap_or_else(|| rfc_hash(root.unwrap_or(&message.rfc_id)));
    let mut remember = connection.prepare_cached(
        "INSERT OR IGNORE INTO thread_refs (account, rfc_hash, thread) VALUES (?1, ?2, ?3)",
    )?;
    for name in names {
        remember.execute(params![account, name, thread])?;
    }
    Ok(thread)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_found_without_reading_all_mail_of_its_account() {
        let store = MailStore::in_memory().unwrap();
        let connection = store.writer();
        let query = format!("EXPLAIN QUERY PLAN {}", messages_of(IDS_OF_THREAD));
        let mut statement = connection.prepare(&query).unwrap();
        let steps = statement.query_map(params!["jana@example.com", 1], |row| row.get("detail"));
        let steps: Vec<String> = steps.unwrap().collect::<Result<_, _>>().unwrap();
        let plan = steps.join("\n");
        assert!(plan.contains("messages_by_thread"), "{plan}");
        assert!(!plan.contains("messages_by_stamp"), "{plan}");
    }
}
