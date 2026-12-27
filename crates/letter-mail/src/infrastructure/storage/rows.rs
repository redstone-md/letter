use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use rusqlite::{Row, types::Type};
use serde::{Serialize, de::DeserializeOwned};

use crate::domain::{
    address::Address,
    folder::FolderId,
    message::{Message, MessageId, MessageState, MessageSummary},
};

pub(super) const SUMMARY_COLUMNS: &str = "m.id, m.account, m.folder, m.thread_key, m.from_name,
    m.from_email, m.subject, m.preview, m.sent_at, m.uid, m.seen, m.flagged, m.spam_score,
    m.outgoing, m.attachments <> '[]', m.is_partial";

pub(super) const MESSAGE_COLUMNS: &str = "m.id, m.account, m.folder, m.thread_key, m.from_name,
    m.from_email, m.subject, m.body, m.sent_at, m.uid, m.seen, m.flagged, m.spam_score,
    m.outgoing, m.attachments, m.rfc_id, m.refs, m.chat_key, m.recipients,
    EXISTS (SELECT 1 FROM message_html h WHERE h.message = m.id), m.is_partial";

pub(super) fn to_json<T: Serialize>(value: &T) -> rusqlite::Result<String> {
    serde_json::to_string(value)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn from_json<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    serde_json::from_str(&row.get::<_, String>(index)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}

pub(super) fn date_from(row: &Row<'_>, index: usize) -> rusqlite::Result<DateTime<Utc>> {
    let seconds: i64 = row.get(index)?;
    Ok(DateTime::from_timestamp(seconds, 0).unwrap_or(DateTime::UNIX_EPOCH))
}

fn state_from(row: &Row<'_>) -> rusqlite::Result<MessageState> {
    Ok(MessageState {
        uid: row.get(9)?,
        seen: row.get(10)?,
        flagged: row.get(11)?,
        spam_score: row.get(12)?,
        is_partial: row.get("is_partial")?,
    })
}

pub(super) fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<MessageSummary> {
    Ok(MessageSummary {
        id: MessageId(row.get(0)?),
        account: AccountId::from_address(&row.get::<_, String>(1)?),
        folder: FolderId(row.get(2)?),
        thread_key: row.get(3)?,
        from: Address::new(row.get::<_, String>(4)?, row.get::<_, String>(5)?),
        subject: row.get(6)?,
        preview: row.get(7)?,
        sent_at: date_from(row, 8)?,
        state: state_from(row)?,
        outgoing: row.get(13)?,
        has_attachments: row.get(14)?,
    })
}

pub(super) fn message_from_row(row: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: MessageId(row.get(0)?),
        account: AccountId::from_address(&row.get::<_, String>(1)?),
        folder: FolderId(row.get(2)?),
        thread_key: row.get(3)?,
        from: Address::new(row.get::<_, String>(4)?, row.get::<_, String>(5)?),
        subject: row.get(6)?,
        body: row.get(7)?,
        sent_at: date_from(row, 8)?,
        state: state_from(row)?,
        outgoing: row.get(13)?,
        attachments: from_json(row, 14)?,
        rfc_id: row.get(15)?,
        references: from_json(row, 16)?,
        chat_key: row.get(17)?,
        recipients: from_json(row, 18)?,
        has_html: row.get(19)?,
    })
}
