use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{Address, Arrival, ArrivalSource, MessageKey, Place};
use rusqlite::{Row, types::Type};
use serde::{Serialize, de::DeserializeOwned};

use crate::domain::{
    folder::FolderId,
    message::{Message, MessageId, MessageState, MessageSummary, ReadStage},
};

pub(super) const SUMMARY_COLUMNS: &str = "m.id, m.account, m.folder, m.thread_key, m.from_name,
    m.from_email, m.subject, m.preview, m.sent_at, m.uid, m.seen, m.flagged, m.gmail_id,
    m.outgoing, m.attachments <> '[]', m.stage, m.stable_key, m.place, m.arrived_at,
    m.arrival_source, m.arrival_uncertain";

pub(super) const MESSAGE_COLUMNS: &str = "m.id, m.account, m.folder, m.thread_key, m.from_name,
    m.from_email, m.subject, m.body, m.sent_at, m.uid, m.seen, m.flagged, m.gmail_id,
    m.outgoing, m.attachments, m.rfc_id, m.refs, m.chat_key, m.recipients,
    EXISTS (SELECT 1 FROM message_html h WHERE h.message = m.id), m.stage, m.stable_key, m.place,
    m.arrived_at, m.arrival_source, m.arrival_uncertain";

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
        gmail_id: row
            .get::<_, Option<i64>>("gmail_id")?
            .map(i64::cast_unsigned),
        stage: ReadStage::from_code(row.get("stage")?),
    })
}

pub(super) fn source_code(source: ArrivalSource) -> i64 {
    match source {
        ArrivalSource::Unknown => 0,
        ArrivalSource::Received => 1,
        ArrivalSource::InternalDate => 2,
    }
}

fn arrival_from(row: &Row<'_>) -> rusqlite::Result<Arrival> {
    let at: Option<i64> = row.get("arrived_at")?;
    Ok(Arrival {
        at: at.and_then(|seconds| DateTime::from_timestamp(seconds, 0)),
        source: match row.get::<_, i64>("arrival_source")? {
            1 => ArrivalSource::Received,
            2 => ArrivalSource::InternalDate,
            _ => ArrivalSource::Unknown,
        },
        is_uncertain: row.get("arrival_uncertain")?,
    })
}

pub(super) fn key_from(row: &Row<'_>, column: &str) -> rusqlite::Result<MessageKey> {
    let text: String = row.get(column)?;
    MessageKey::parse(&text).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            row.as_ref().column_index(column).unwrap_or_default(),
            Type::Text,
            format!("{text} is not a message key").into(),
        )
    })
}

pub(super) fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<MessageSummary> {
    Ok(MessageSummary {
        id: MessageId(row.get(0)?),
        key: key_from(row, "stable_key")?,
        place: Place::from_code(row.get("place")?),
        arrival: arrival_from(row)?,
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
        key: key_from(row, "stable_key")?,
        place: Place::from_code(row.get("place")?),
        arrival: arrival_from(row)?,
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
