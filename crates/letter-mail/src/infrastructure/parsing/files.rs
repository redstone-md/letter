//! Attached files, and the pictures that belong to the page instead.

use std::collections::HashSet;

use letter_core::Attachment;
use mail_parser::{MessagePart, MessageRef};

use super::{alternatives::is_broken, html::embedded, names::file_name};
use crate::domain::message::{AttachedFile, InlineImage};

/// The parts of a message that are neither text nor structure.
pub(super) struct Files<'m> {
    message: MessageRef<'m>,
    /// Content ids that the page shows.
    embedded: HashSet<String>,
}

impl<'m> Files<'m> {
    pub fn new(message: MessageRef<'m>, markup: Option<&str>) -> Self {
        Self {
            message,
            embedded: markup.map(embedded).unwrap_or_default(),
        }
    }

    pub fn pictures(&self) -> Vec<InlineImage> {
        self.message
            .parts()
            .filter(|part| self.is_shown(part))
            .filter_map(|part| {
                Some(InlineImage {
                    content_id: part.content_id()?.to_owned(),
                    data: part.decoded().into_owned(),
                })
            })
            .collect()
    }

    /// The names of the pictures that the page shows.
    pub fn picture_names(&self) -> impl Iterator<Item = String> {
        self.message
            .parts()
            .filter(|part| self.is_shown(part))
            .enumerate()
            .map(|(index, part)| file_name(&part, index))
    }

    pub fn list(&self) -> Vec<Attachment> {
        self.attached()
            .enumerate()
            .map(|(index, part)| Attachment {
                name: file_name(&part, index),
                size: part.decoded_len() as u64,
                media_type: media_type(&part),
            })
            .collect()
    }

    /// The file at a position in `list`.
    pub fn get(&self, index: usize) -> Option<AttachedFile> {
        let part = self.attached().nth(index)?;
        Some(AttachedFile {
            name: file_name(&part, index),
            data: part.decoded().into_owned(),
        })
    }

    fn attached(&self) -> impl Iterator<Item = MessagePart<'m>> {
        self.message
            .attachments()
            // Another form of the text for one mail program.
            .filter(|part| !part.is_content_type("text", "x-amp-html"))
            // The reader sees its text already.
            .filter(|part| !is_broken(part))
            .filter(|part| !self.is_shown(part))
    }

    /// Only a picture can be part of the page. Another file stays in the list,
    /// also when the page names it.
    fn is_shown(&self, part: &MessagePart<'_>) -> bool {
        let is_picture = || {
            let kind = media_type(part);
            let by_name = || {
                let name = part.attachment_name().unwrap_or_default();
                mime_guess::from_path(name)
                    .first()
                    .is_some_and(|kind| kind.type_() == mime_guess::mime::IMAGE)
            };
            kind.starts_with("image/") || (kind == "application/octet-stream" && by_name())
        };
        part.content_id()
            .is_some_and(|id| self.embedded.contains(id) && is_picture())
    }
}

/// Lowercase, or empty when the sender named none.
pub(super) fn media_type(part: &MessagePart<'_>) -> String {
    part.content_type()
        .and_then(|kind| Some(format!("{}/{}", kind.ctype(), kind.subtype()?).to_lowercase()))
        .unwrap_or_default()
}
