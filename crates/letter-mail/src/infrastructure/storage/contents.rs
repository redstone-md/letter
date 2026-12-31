use letter_core::{AlternativeKind, MessageContent};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Serialize, Serializer, ser::Error as _};
use serde_json::Value;

use super::{
    MailStore,
    documents::add_documents,
    packing::{pack, pack_json, unpack, unpack_json},
};
use crate::domain::{
    error::MailError,
    message::{IncomingMessage, MessageId},
};

/// The two texts that have a column of their own, with the number that
/// `contents.body_in` uses for them.
const TEXTS: [(AlternativeKind, &str, i64); 2] = [
    (AlternativeKind::Plain, "plain", 1),
    (AlternativeKind::Html, "html", 2),
];

impl MailStore {
    /// What the message says, as it was parsed, with the text of its documents
    /// as far as it was read.
    pub fn content(&self, id: MessageId) -> Result<MessageContent, MailError> {
        content_of(&self.reader(), id.0)?.ok_or(MailError::MessageNotFound(id.0))
    }
}

pub(super) fn content_of(
    connection: &Connection,
    message: i64,
) -> rusqlite::Result<Option<MessageContent>> {
    let content = connection
        .prepare_cached("SELECT envelope, plain, html FROM contents WHERE message = ?1")?
        .query_row([message], |row| {
            let mut content: MessageContent = unpack_json(row, "envelope")?;
            for (kind, column, _) in TEXTS {
                if let Some(text) = unpack(row, column)?
                    && let Some(part) = first_of(&mut content, kind)
                {
                    *part = text;
                }
            }
            Ok(content)
        })
        .optional()?;
    let Some(mut content) = content else {
        return Ok(None);
    };
    add_documents(connection, message, &mut content)?;
    Ok(Some(content))
}

fn first_of(content: &mut MessageContent, kind: AlternativeKind) -> Option<&mut String> {
    content
        .alternatives
        .iter_mut()
        .find(|part| part.kind == kind)
        .map(|part| &mut part.text)
}

/// `MessageContent` without its empty fields, which are most of them. Reading
/// fills them in again, because the type has a default for each.
struct Sparse<'a>(&'a MessageContent);

impl Serialize for Sparse<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut fields = serde_json::to_value(self.0).map_err(S::Error::custom)?;
        if let Some(fields) = fields.as_object_mut() {
            fields.retain(|_, value| match value {
                Value::Null | Value::Bool(false) => false,
                Value::String(text) => !text.is_empty(),
                Value::Array(items) => !items.is_empty(),
                _ => true,
            });
        }
        fields.serialize(serializer)
    }
}

/// Every text is stored once: the reader's text is nearly always one of the
/// alternatives.
pub(super) fn insert_content(
    connection: &Connection,
    message: i64,
    incoming: &IncomingMessage,
) -> rusqlite::Result<()> {
    let mut envelope = incoming.content.clone();
    let mut packed = [None, None];
    let mut body_in = 0;
    for (slot, (kind, _, number)) in packed.iter_mut().zip(TEXTS) {
        let Some(text) = first_of(&mut envelope, kind).map(std::mem::take) else {
            continue;
        };
        if body_in == 0 && text == incoming.body {
            body_in = number;
        }
        *slot = Some(pack(&text)?);
    }
    let body = (body_in == 0).then(|| pack(&incoming.body)).transpose()?;
    let [plain, html] = packed;
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO contents (message, rfc_id, envelope, plain, html, body_in, body)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![
            message,
            incoming.rfc_id,
            pack_json(&Sparse(&envelope))?,
            plain,
            html,
            body_in,
            body
        ])?;
    Ok(())
}

/// Keeps the headers of a message that has no text here yet.
pub(super) fn save_envelope(
    connection: &Connection,
    message: i64,
    content: &MessageContent,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached("UPDATE contents SET envelope = ?2 WHERE message = ?1")?
        .execute(params![message, pack_json(&Sparse(content))?])?;
    Ok(())
}

/// The reader's text, from a row with every column of `contents`.
pub(super) fn body_from(row: &Row<'_>) -> rusqlite::Result<String> {
    let number: i64 = row.get("body_in")?;
    let column = TEXTS
        .iter()
        .find(|(_, _, text)| *text == number)
        .map_or("body", |(_, column, _)| column);
    Ok(unpack(row, column)?.unwrap_or_default())
}
