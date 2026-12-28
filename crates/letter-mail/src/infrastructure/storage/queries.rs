use letter_accounts::AccountId;
use rusqlite::{OptionalExtension, params};

use super::{
    MailStore,
    places::PLACED,
    rows::{MESSAGE_COLUMNS, SUMMARY_COLUMNS, date_from, message_from_row, summary_from_row},
};
use crate::domain::{
    conversation::Chat,
    error::MailError,
    message::{Message, MessageId, MessageSummary},
    scope::{ListCursor, MailScope},
};

/// Folders whose messages never appear in chats.
const HIDDEN_FROM_CHATS: &str = "SELECT id FROM folders WHERE role IN ('spam', 'trash', 'drafts')";

impl MailStore {
    /// The newest messages of a scope.
    pub fn list(&self, scope: &MailScope, limit: usize) -> Result<Vec<MessageSummary>, MailError> {
        self.list_below(scope, None, limit)
    }

    /// The next page of a scope: the messages below `cursor`, newest first.
    pub fn list_below(
        &self,
        scope: &MailScope,
        cursor: Option<ListCursor>,
        limit: usize,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let in_folders = "m.folder IN (
                 SELECT id FROM folders
                 WHERE (?1 IS NULL OR id = ?1)
                   AND (?2 IS NULL OR role = ?2)
                   AND (?3 IS NULL OR account = ?3))";
        let in_place =
            format!("m.place = ?1 AND ?2 IS NULL AND (?3 IS NULL OR m.account = ?3) AND {PLACED}");
        let (number, role, account, filter) = match scope {
            MailScope::Folder(id) => (Some(id.0), None, None, in_folders),
            MailScope::Role { account, role } => {
                (None, Some(role.as_str()), account.as_ref(), in_folders)
            }
            MailScope::Place { account, place } => (
                Some(place.code()),
                None,
                account.as_ref(),
                in_place.as_str(),
            ),
        };
        // Compared as a pair, so that messages of the same second are neither
        // repeated nor skipped.
        let below = cursor.map_or("", |_| "AND (m.sent_at, m.id) < (?5, ?6)");
        let connection = self.connection();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {SUMMARY_COLUMNS} FROM messages m WHERE {filter} {below}
             ORDER BY m.sent_at DESC, m.id DESC LIMIT ?4"
        ))?;
        let account = account.map(AccountId::as_str);
        let limit = limit as i64;
        let rows = match cursor {
            Some(cursor) => statement.query_map(
                params![number, role, account, limit, cursor.sent_at, cursor.id.0],
                summary_from_row,
            )?,
            None => statement.query_map(params![number, role, account, limit], summary_from_row)?,
        };
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Finds messages that contain every word of the query, newest first.
    pub fn search(
        &self,
        account: Option<&AccountId>,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let expression = match_expression(query);
        if expression.is_empty() {
            return Ok(Vec::new());
        }
        let connection = self.connection();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {SUMMARY_COLUMNS} FROM messages_text t JOIN messages m ON m.id = t.rowid
             WHERE messages_text MATCH ?1 AND (?2 IS NULL OR m.account = ?2)
             ORDER BY m.sent_at DESC LIMIT ?3"
        ))?;
        let account = account.map(AccountId::as_str);
        let messages = statement
            .query_map(params![expression, account, limit as i64], summary_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(messages)
    }

    pub fn message(&self, id: MessageId) -> Result<Message, MailError> {
        self.connection()
            .query_row(
                &format!("SELECT {MESSAGE_COLUMNS} FROM messages m WHERE m.id = ?1"),
                [id.0],
                message_from_row,
            )
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    /// Every message of a thread, oldest first, one copy of each.
    pub fn thread(&self, account: &AccountId, key: &str) -> Result<Vec<Message>, MailError> {
        self.conversation("m.thread_key", account, key)
    }

    /// Every message of a chat, oldest first, one copy of each.
    pub fn chat(&self, account: &AccountId, key: &str) -> Result<Vec<Message>, MailError> {
        self.conversation("m.chat_key", account, key)
    }

    fn conversation(
        &self,
        key_column: &str,
        account: &AccountId,
        key: &str,
    ) -> Result<Vec<Message>, MailError> {
        let connection = self.connection();
        // The same message can sit in two folders, such as Inbox and Archive.
        // The plus sign keeps SQLite from walking the whole account by rfc_id.
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM messages m
             WHERE m.account = ?1 AND {key_column} = ?2 AND m.folder NOT IN ({HIDDEN_FROM_CHATS})
             GROUP BY +m.rfc_id ORDER BY m.sent_at, m.id"
        ))?;
        let messages = statement
            .query_map([account.as_str(), key], message_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(messages)
    }

    pub fn chats(&self, account: Option<&AccountId>, limit: usize) -> Result<Vec<Chat>, MailError> {
        let connection = self.connection();
        // SQLite fills bare columns from the row that holds MAX(sent_at). The
        // title prefers a received message: its sender signed with a name.
        let mut statement = connection.prepare_cached(&format!(
            "SELECT m.account, m.chat_key,
                 COALESCE((SELECT i.chat_title FROM messages i
                     WHERE i.account = m.account AND i.chat_key = m.chat_key AND i.outgoing = 0
                     ORDER BY i.sent_at DESC LIMIT 1), m.chat_title),
                 CASE WHEN m.preview = '' THEN m.subject ELSE m.preview END,
                 MAX(m.sent_at), m.outgoing, SUM(m.seen = 0 AND m.outgoing = 0)
             FROM messages m
             WHERE (?1 IS NULL OR m.account = ?1) AND m.folder NOT IN ({HIDDEN_FROM_CHATS})
             GROUP BY m.account, m.chat_key ORDER BY MAX(m.sent_at) DESC LIMIT ?2"
        ))?;
        let chats = statement
            .query_map(
                params![account.map(AccountId::as_str), limit as i64],
                |row| {
                    Ok(Chat {
                        account: AccountId::from_address(&row.get::<_, String>(0)?),
                        key: row.get(1)?,
                        title: row.get(2)?,
                        preview: row.get(3)?,
                        last_at: date_from(row, 4)?,
                        last_is_outgoing: row.get(5)?,
                        unread: row.get(6)?,
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(chats)
    }
}

/// Quotes every word, so user input can never be read as FTS5 syntax.
fn match_expression(query: &str) -> String {
    query
        .split_whitespace()
        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ")
}
