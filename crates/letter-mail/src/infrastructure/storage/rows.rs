use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{
    Address, Arrival, ArrivalSource, ContentMark, FactRecord, MailKind, MessageKey, Place,
};
use rusqlite::{Row, types::Type};

use crate::domain::{
    folder::{FolderId, FolderRole},
    message::{MessageId, MessageState, MessageSummary, ReadStage},
};

/// Every column of a list row. Queries that use it name the message `m` and
/// join with `SUMMARY_TABLES`.
pub(super) const SUMMARY_COLUMNS: &str = "m.id, a.address, m.folder, m.thread, s.name, s.email,
    m.subject, m.preview, m.sent_at, m.uid, m.seen, m.flagged, m.outgoing, m.has_files, m.stage,
    m.stamp, m.place, m.arrived_at, m.arrival_source, m.arrival_uncertain";

/// The planner must start from the message: the other two are looked up by id.
pub(super) const SUMMARY_TABLES: &str = "messages m
    CROSS JOIN accounts a ON a.id = m.account CROSS JOIN senders s ON s.id = m.sender";

/// The number that the triggers and the partial indexes know a role by.
pub(super) fn role_code(role: FolderRole) -> i64 {
    match role {
        FolderRole::Inbox => 0,
        FolderRole::Sent => 1,
        FolderRole::Drafts => 2,
        FolderRole::Archive => 3,
        FolderRole::Spam => 4,
        FolderRole::Trash => 5,
        FolderRole::Other => 6,
    }
}

pub(super) fn role_from_code(code: i64) -> FolderRole {
    FolderRole::STANDARD
        .into_iter()
        .find(|role| role_code(*role) == code)
        .unwrap_or(FolderRole::Other)
}

pub(super) fn kind_code(kind: MailKind) -> i64 {
    match kind {
        MailKind::Person => 0,
        MailKind::Infrastructure => 1,
        MailKind::Money => 2,
        MailKind::Travel => 3,
        MailKind::Security => 4,
        MailKind::Social => 5,
        MailKind::Newsletter => 6,
        MailKind::Advert => 7,
        MailKind::Unknown => 8,
    }
}

pub(super) fn kind_from_code(code: i64) -> Option<MailKind> {
    MailKind::ALL
        .into_iter()
        .find(|kind| kind_code(*kind) == code)
}

pub(super) fn mark_bit(mark: ContentMark) -> i64 {
    match mark {
        ContentMark::Code => 1,
        ContentMark::Amount => 2,
        ContentMark::SignIn => 4,
    }
}

/// The type and the marks that an analysis found, as `messages` holds them.
pub(super) fn searched_facts(records: &[FactRecord]) -> (Option<i64>, i64) {
    let words = |kind| {
        records
            .iter()
            .filter(move |record| record.kind == kind)
            .map(|record| record.value.as_str())
    };
    let kind = words(FactRecord::TYPE).find_map(MailKind::from_word);
    let marks = ContentMark::ALL
        .into_iter()
        .filter(|mark| words(FactRecord::MARK).any(|word| word == mark.word()))
        .fold(0, |bits, mark| bits | mark_bit(mark));
    (kind.map(kind_code), marks)
}

pub(super) fn source_code(source: ArrivalSource) -> i64 {
    match source {
        ArrivalSource::Unknown => 0,
        ArrivalSource::Received => 1,
        ArrivalSource::InternalDate => 2,
    }
}

pub(super) fn date_from(seconds: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(seconds, 0).unwrap_or(DateTime::UNIX_EPOCH)
}

/// The part of a key that `messages.stamp` holds; the account has its own
/// column.
pub(super) fn stamp_of(key: &MessageKey) -> String {
    let text = key.to_string();
    text.split_once('|')
        .map_or(text.as_str(), |(stamp, _)| stamp)
        .to_owned()
}

pub(super) fn key_from(address: &str, stamp: &str) -> rusqlite::Result<MessageKey> {
    let text = format!("{stamp}|{address}");
    MessageKey::parse(&text).ok_or_else(|| {
        let error = format!("{text} is not a message key");
        rusqlite::Error::FromSqlConversionFailure(0, Type::Text, error.into())
    })
}

/// Reads by position, because lists read a thousand rows at once.
pub(super) fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<MessageSummary> {
    let address: String = row.get(1)?;
    let stamp: String = row.get(15)?;
    let arrived_at: Option<i64> = row.get(17)?;
    Ok(MessageSummary {
        id: MessageId(row.get(0)?),
        key: key_from(&address, &stamp)?,
        account: AccountId::from_address(&address),
        folder: FolderId(row.get(2)?),
        thread_key: row.get::<_, i64>(3)?.to_string(),
        from: Address::new(row.get::<_, String>(4)?, row.get::<_, String>(5)?),
        subject: row.get(6)?,
        preview: row.get(7)?,
        sent_at: date_from(row.get(8)?),
        state: MessageState {
            uid: row.get(9)?,
            gmail_id: stamp.strip_prefix("gm:").and_then(|id| id.parse().ok()),
            seen: row.get(10)?,
            flagged: row.get(11)?,
            stage: ReadStage::from_code(row.get(14)?),
        },
        outgoing: row.get(12)?,
        has_attachments: row.get(13)?,
        place: Place::from_code(row.get(16)?),
        arrival: Arrival {
            at: arrived_at.and_then(|seconds| DateTime::from_timestamp(seconds, 0)),
            source: match row.get::<_, i64>(18)? {
                1 => ArrivalSource::Received,
                2 => ArrivalSource::InternalDate,
                _ => ArrivalSource::Unknown,
            },
            is_uncertain: row.get(19)?,
        },
    })
}
