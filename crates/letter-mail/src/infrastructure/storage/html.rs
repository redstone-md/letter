use std::io::{Read, Write};

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use rusqlite::{Connection, OptionalExtension, params, types::Type};

use super::MailStore;
use crate::domain::{
    error::MailError,
    message::{HtmlBody, InlineImage, MessageId},
};

impl MailStore {
    /// The designed version of a message, if it has one.
    pub fn html(&self, id: MessageId) -> Result<Option<HtmlBody>, MailError> {
        let connection = self.connection();
        let markup = connection
            .query_row(
                "SELECT markup FROM message_html WHERE message = ?1",
                [id.0],
                |row| {
                    unpack(&row.get::<_, Vec<u8>>(0)?).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(0, Type::Blob, Box::new(error))
                    })
                },
            )
            .optional()?;
        let Some(markup) = markup else {
            return Ok(None);
        };
        let images = connection
            .prepare_cached("SELECT content_id, data FROM inline_images WHERE message = ?1")?
            .query_map([id.0], |row| {
                Ok(InlineImage {
                    content_id: row.get(0)?,
                    data: row.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(Some(HtmlBody { markup, images }))
    }
}

pub(super) fn insert_html(
    connection: &Connection,
    message: i64,
    html: &HtmlBody,
) -> rusqlite::Result<()> {
    let markup = pack(&html.markup)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    connection.execute(
        "INSERT INTO message_html (message, markup) VALUES (?1, ?2)",
        params![message, markup],
    )?;
    let mut statement = connection.prepare_cached(
        "INSERT OR IGNORE INTO inline_images (message, content_id, data) VALUES (?1, ?2, ?3)",
    )?;
    for image in &html.images {
        statement.execute(params![message, image.content_id, image.data])?;
    }
    Ok(())
}

pub(super) fn pack(text: &str) -> std::io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes())?;
    encoder.finish()
}

pub(super) fn unpack(bytes: &[u8]) -> std::io::Result<String> {
    let mut text = String::new();
    ZlibDecoder::new(bytes).read_to_string(&mut text)?;
    Ok(text)
}
