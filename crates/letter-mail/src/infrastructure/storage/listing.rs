//! Whole lists by their ids. An id is eight bytes and holds the date, so the
//! order of half a million messages fits into memory, and a window needs the
//! rows themselves only where it stands.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{Address, MessageContent};
use rusqlite::{Connection, Params, params};

use super::{
    MailStore,
    ids::{date_of, first_at},
    packing::unpack_json,
    queries::{numbered, rows_by_id, whole},
    rows::kind_code,
};
use crate::domain::{
    error::MailError,
    message::{MessageId, MessageSummary},
    scope::{ListFilter, MailScope},
};

const IN_FOLDER: &str = "x.folder = ?1 AND ?2 IS NULL";
const IN_ROLE: &str = "x.folder IN (SELECT f.id FROM folders f WHERE f.role = ?1
    AND (?2 IS NULL OR f.account = (SELECT id FROM accounts WHERE address = ?2)))";
const IN_PLACE: &str = "x.account IN (SELECT id FROM accounts WHERE ?2 IS NULL OR address = ?2)
    AND x.place = ?1 AND x.shown = 1";
const IN_SPAM: &str = "x.id IN (
    SELECT s.id FROM folders f CROSS JOIN messages s ON s.folder = f.id WHERE f.role = 4
      AND (?2 IS NULL OR f.account = (SELECT id FROM accounts WHERE address = ?2))
    UNION SELECT s.id FROM accounts a CROSS JOIN messages s
    WHERE (?2 IS NULL OR a.address = ?2) AND s.account = a.id AND s.place = ?1 AND s.shown = 1
      AND NOT EXISTS (SELECT 1 FROM messages o
          WHERE o.account = s.account AND o.stamp = s.stamp AND o.role = 4))";
const UNREAD: &str = "x.shown = 1 AND x.seen = 0 AND x.place <> ?1
    AND (?2 IS NULL OR x.account = (SELECT id FROM accounts WHERE address = ?2))";

impl MailStore {
    /// The ids of a scope, newest first: all of them, or the first `limit`.
    /// The whole list is read from an index alone, which takes a moment when it
    /// is long, so a window asks for the first page before.
    pub fn list_ids(
        &self,
        scope: &MailScope,
        filter: &ListFilter,
        limit: Option<usize>,
    ) -> Result<Vec<MessageId>, MailError> {
        let scope = whole(scope);
        let scope = scope.as_ref();
        let (condition, before) = match scope {
            MailScope::Folder(_) => (IN_FOLDER, None),
            MailScope::Role { .. } => (IN_ROLE, None),
            MailScope::Place { .. } => (IN_PLACE, None),
            MailScope::Spam { .. } => (IN_SPAM, None),
            MailScope::Unread { before, .. } => (UNREAD, Some(*before)),
        };
        // The planner takes the index of the scope, which is short when the
        // scope is. A condition is only answered by the one that holds all.
        let is_wide = !filter.is_empty() || matches!(scope, MailScope::Unread { .. });
        let index = if is_wide {
            "INDEXED BY messages_searched"
        } else {
            ""
        };
        let order = match limit {
            Some(limit) => format!("ORDER BY x.id DESC LIMIT {limit}"),
            None => String::new(),
        };
        let conditions = conditions_of(filter);
        let sql = format!(
            "SELECT x.id FROM messages x {index} WHERE {condition}
             AND x.id < ?3 AND ?4 IS ?4 {conditions} {order}"
        );
        let (number, account) = numbered(scope);
        let before = before.map_or(i64::MAX, first_at);
        let values = params![number, account, before, filter.sender];
        if limit.is_some() {
            return ids_of(&self.reader(), &sql, values);
        }
        // Pages of rows do not wait for the whole list.
        let mut ids = ids_of(&self.searcher(), &sql, values)?;
        ids.sort_unstable_by(|one, other| other.cmp(one));
        Ok(ids)
    }

    /// The list rows of these messages, newest first. Those that are gone are
    /// left out.
    pub fn rows_of(&self, ids: &[MessageId]) -> Result<Vec<MessageSummary>, MailError> {
        let ids: Vec<i64> = ids.iter().map(|id| id.0).collect();
        rows_by_id(&self.reader(), &ids)
    }

    /// The accounts that have at least one of these messages.
    pub fn accounts_of(&self, ids: &[MessageId]) -> Result<Vec<AccountId>, MailError> {
        let ids: Vec<i64> = ids.iter().map(|id| id.0).collect();
        let connection = self.searcher();
        let mut statement = connection.prepare_cached(
            "SELECT address FROM accounts WHERE id IN (
                 SELECT m.account FROM json_each(?1) j
                 CROSS JOIN messages m INDEXED BY messages_searched ON m.id = j.value)
             ORDER BY id",
        )?;
        let addresses = statement.query_map([serde_json::Value::from(ids).to_string()], |row| {
            Ok(AccountId::from_address(&row.get::<_, String>(0)?))
        })?;
        Ok(addresses.collect::<Result<_, _>>()?)
    }

    /// To whom these messages went, for lists of own mail.
    pub fn recipients_of(
        &self,
        ids: &[MessageId],
    ) -> Result<HashMap<MessageId, Vec<Address>>, MailError> {
        let connection = self.reader();
        let mut statement =
            connection.prepare_cached("SELECT envelope FROM contents WHERE message = ?1")?;
        let mut known = HashMap::with_capacity(ids.len());
        for id in ids {
            let mut rows = statement.query([id.0])?;
            if let Some(row) = rows.next()? {
                let content: MessageContent = unpack_json(row, "envelope")?;
                known.insert(*id, content.recipients().cloned().collect());
            }
        }
        Ok(known)
    }
}

pub(super) fn ids_of(
    connection: &Connection,
    sql: &str,
    values: impl Params,
) -> Result<Vec<MessageId>, MailError> {
    let mut statement = connection.prepare_cached(sql)?;
    let ids = statement.query_map(values, |row| row.get(0).map(MessageId))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

impl MessageId {
    /// The moment that decides where the message stands in lists.
    pub fn listed_at(self) -> Option<DateTime<Utc>> {
        date_of(self.0)
    }

    /// The lowest id of a moment: everything from it on arrived then or later.
    pub fn first_of(moment: DateTime<Utc>) -> Self {
        Self(first_at(moment))
    }
}

fn conditions_of(filter: &ListFilter) -> String {
    let mut conditions = String::new();
    let mut and = |condition: String| {
        conditions.push_str(" AND ");
        conditions.push_str(&condition);
    };
    if let Some(since) = filter.unread_since {
        and(format!("x.seen = 0 AND x.id >= {}", first_at(since)));
    }
    if filter.with_files {
        and("x.has_files = 1".to_owned());
    }
    if !filter.kinds.is_empty() {
        let codes: Vec<_> = filter
            .kinds
            .iter()
            .map(|kind| kind_code(*kind).to_string())
            .collect();
        and(format!("x.kind IN ({})", codes.join(", ")));
    }
    if let Some(place) = filter.place {
        and(format!("x.shown = 1 AND x.place = {}", place.code()));
    }
    if filter.sender.is_some() {
        and("x.sender IN (SELECT id FROM senders WHERE email = ?4 COLLATE NOCASE)".to_owned());
    }
    conditions
}
