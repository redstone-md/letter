use std::borrow::Cow;

use letter_accounts::AccountId;
use letter_core::{MessageContent, Place};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{
    MailStore,
    contents::body_from,
    ids::first_at,
    packing::unpack_json,
    rows::{SUMMARY_COLUMNS, SUMMARY_TABLES, role_code, summary_from_row},
};
use crate::domain::{
    error::MailError,
    folder::FolderRole,
    message::{Message, MessageId, MessageSummary},
    scope::{ListCursor, MailScope},
};

// Each statement takes the newest ids of every folder or account from an index
// that is sorted already, and merges these few. One index therefore serves one
// folder, one account and all of them, and no list is ever sorted as a whole.
// The range starts at the last id that can still be on the page, so nothing but
// the index is read before the page is known.

const IN_FOLDER: &str = "SELECT x.id FROM messages x
    WHERE x.folder = ?1 AND x.id < ?2 ORDER BY x.id DESC LIMIT ?3";

const IN_ROLE: &str = "SELECT x.id
    FROM folders f CROSS JOIN messages x INDEXED BY messages_by_folder
    WHERE f.role = ?1 AND (?4 IS NULL OR f.account = (SELECT id FROM accounts WHERE address = ?4))
      AND x.folder = f.id AND x.id < ?2 AND x.id >= COALESCE((
          SELECT y.id FROM messages y WHERE y.folder = f.id AND y.id < ?2
          ORDER BY y.id DESC LIMIT 1 OFFSET ?3 - 1), -(1 << 62))
    ORDER BY x.id DESC LIMIT ?3";

const IN_PLACE: &str = "SELECT x.id
    FROM accounts a CROSS JOIN messages x INDEXED BY messages_by_place
    WHERE (?4 IS NULL OR a.address = ?4)
      AND x.account = a.id AND x.place = ?1 AND x.shown = 1 AND x.id < ?2
      AND x.id >= COALESCE((
          SELECT y.id FROM messages y
          WHERE y.account = a.id AND y.place = ?1 AND y.shown = 1 AND y.id < ?2
          ORDER BY y.id DESC LIMIT 1 OFFSET ?3 - 1), -(1 << 62))
    ORDER BY x.id DESC LIMIT ?3";

/// The newest of both halves; an outer query puts them in order.
const IN_SPAM: &str = "SELECT id FROM (SELECT x.id
    FROM folders f CROSS JOIN messages x INDEXED BY messages_by_folder
    WHERE f.role = 4 AND (?4 IS NULL OR f.account = (SELECT id FROM accounts WHERE address = ?4))
      AND x.folder = f.id AND x.id < ?2
    ORDER BY x.id DESC LIMIT ?3)
    UNION SELECT id FROM (SELECT x.id
    FROM accounts a CROSS JOIN messages x INDEXED BY messages_by_place
    WHERE (?4 IS NULL OR a.address = ?4)
      AND x.account = a.id AND x.place = ?1 AND x.shown = 1 AND x.id < ?2
      AND NOT EXISTS (SELECT 1 FROM messages o
          WHERE o.account = x.account AND o.stamp = x.stamp AND o.role = 4)
    ORDER BY x.id DESC LIMIT ?3)
    ORDER BY id DESC LIMIT ?3";

/// Goes down the ids themselves: whoever comes with a pile of unread mail finds
/// a page of it soon.
const UNREAD: &str = "SELECT x.id FROM messages x
    WHERE x.shown = 1 AND x.seen = 0 AND x.place <> ?1 AND x.id < ?2
      AND (?4 IS NULL OR x.account = (SELECT id FROM accounts WHERE address = ?4))
    ORDER BY x.id DESC LIMIT ?3";

/// Looks at the first fact lines, where the reasons stand.
const IN_PLACE_SAYING: &str = "SELECT x.id
    FROM accounts a CROSS JOIN messages x INDEXED BY messages_by_place
    WHERE x.account = a.id AND x.place = ?1 AND x.shown = 1 AND x.id < ?2
      AND EXISTS (SELECT 1 FROM facts f WHERE f.message = x.id AND f.kind = ?3
          AND (instr(f.value, ?4) > 0 OR instr(f.value, ?5) > 0))
    ORDER BY x.id DESC LIMIT ?6";

/// What `message_from_row` needs beyond a list row.
pub(super) const MESSAGE_COLUMNS: &str =
    "(SELECT c.key FROM chats c WHERE c.id = m.chat) AS chat_key,
    EXISTS (SELECT 1 FROM message_html h WHERE h.message = m.id) AS has_html,
    t.rfc_id, t.envelope, t.body_in, t.body,
    CASE t.body_in WHEN 1 THEN t.plain END AS plain, CASE t.body_in WHEN 2 THEN t.html END AS html";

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
        let below = cursor.map_or(i64::MAX, |cursor| cursor.id.0);
        let limit = limit as i64;
        let connection = self.reader();
        let scope = whole(scope);
        let scope = scope.as_ref();
        if let MailScope::Folder(id) = scope {
            return summaries(&connection, IN_FOLDER, params![id.0, below, limit]);
        }
        let (ids, bound) = match scope {
            MailScope::Role { .. } | MailScope::Folder(_) => (IN_ROLE, below),
            MailScope::Place { .. } => (IN_PLACE, below),
            MailScope::Spam { .. } => (IN_SPAM, below),
            MailScope::Unread { before, .. } => (UNREAD, below.min(first_at(*before))),
        };
        let (number, account) = numbered(scope);
        summaries(&connection, ids, params![number, bound, limit, account])
    }

    /// Messages of a place below `cursor` with a fact of a kind that has one of
    /// two words in its value. It goes through the whole place.
    pub fn list_saying(
        &self,
        place: Place,
        cursor: ListCursor,
        (kind, words): (&str, [&str; 2]),
        limit: usize,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let [one, other] = words;
        let limit = limit as i64;
        summaries(
            &self.reader(),
            IN_PLACE_SAYING,
            params![place.code(), cursor.id.0, kind, one, other, limit],
        )
    }

    /// The interface asks for it, so it waits for no long count.
    pub fn message(&self, id: MessageId) -> Result<Message, MailError> {
        self.lister()
            .prepare_cached(&format!(
                "SELECT {SUMMARY_COLUMNS}, {MESSAGE_COLUMNS} FROM {SUMMARY_TABLES}
                 CROSS JOIN contents t ON t.message = m.id WHERE m.id = ?1"
            ))?
            .query_row([id.0], message_from_row)
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }
}

/// Spam that waits for its move stands in its own folder until then. The list
/// of the folder shows it already: both carry one name.
pub(super) fn whole(scope: &MailScope) -> Cow<'_, MailScope> {
    match scope {
        MailScope::Role {
            account,
            role: FolderRole::Spam,
        } => Cow::Owned(MailScope::Spam {
            account: account.clone(),
        }),
        scope => Cow::Borrowed(scope),
    }
}

/// The number that the statements of a scope compare with, and its account.
pub(super) fn numbered(scope: &MailScope) -> (i64, Option<&str>) {
    let (number, account) = match scope {
        MailScope::Folder(id) => (id.0, &None),
        MailScope::Role { account, role } => (role_code(*role), account),
        MailScope::Place { account, place } => (place.code(), account),
        MailScope::Spam { account } | MailScope::Unread { account, .. } => {
            (Place::Spam.code(), account)
        }
    };
    (number, account.as_ref().map(AccountId::as_str))
}

/// The list rows of the ids that a query finds, newest first.
pub(super) fn summaries(
    connection: &Connection,
    ids: &str,
    parameters: impl rusqlite::Params,
) -> Result<Vec<MessageSummary>, MailError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {SUMMARY_COLUMNS} FROM {SUMMARY_TABLES} WHERE m.id IN ({ids}) ORDER BY m.id DESC"
    ))?;
    let rows = statement
        .query_map(parameters, summary_from_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// The list rows of these messages, newest first, without those that are gone.
pub(super) fn rows_by_id(
    connection: &Connection,
    ids: &[i64],
) -> Result<Vec<MessageSummary>, MailError> {
    let ids = serde_json::Value::from(ids).to_string();
    summaries(connection, "SELECT value FROM json_each(?1)", params![ids])
}

pub(super) fn message_from_row(row: &Row<'_>) -> rusqlite::Result<Message> {
    let summary = summary_from_row(row)?;
    let content: MessageContent = unpack_json(row, "envelope")?;
    Ok(Message {
        id: summary.id,
        key: summary.key,
        account: summary.account,
        folder: summary.folder,
        rfc_id: row.get("rfc_id")?,
        thread_key: summary.thread_key,
        chat_key: row.get("chat_key")?,
        from: summary.from,
        recipients: content.recipients().cloned().collect(),
        references: content.references,
        subject: summary.subject,
        body: body_from(row)?,
        sent_at: summary.sent_at,
        arrival: summary.arrival,
        state: summary.state,
        place: summary.place,
        outgoing: summary.outgoing,
        attachments: content.attachments,
        has_html: row.get("has_html")?,
    })
}
