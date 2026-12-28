use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    packing::{pack, unpack},
};
use crate::domain::{
    error::MailError,
    message::{HtmlBody, InlineImage, MessageId},
};

impl MailStore {
    /// The designed version of a message, if it has one.
    pub fn html(&self, id: MessageId) -> Result<Option<HtmlBody>, MailError> {
        let connection = self.reader();
        let markup = connection
            .query_row(
                "SELECT markup FROM message_html WHERE message = ?1",
                [id.0],
                |row| Ok(unpack(row, "markup")?.unwrap_or_default()),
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
    connection.execute(
        "INSERT INTO message_html (message, markup) VALUES (?1, ?2)",
        params![message, pack(&html.markup)?],
    )?;
    let mut statement = connection.prepare_cached(
        "INSERT OR IGNORE INTO inline_images (message, content_id, data) VALUES (?1, ?2, ?3)",
    )?;
    for image in &html.images {
        statement.execute(params![message, image.content_id, image.data])?;
    }
    Ok(())
}
