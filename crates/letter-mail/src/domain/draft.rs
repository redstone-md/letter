use letter_core::Address;
use serde::{Deserialize, Serialize};

use super::message::{AttachedFile, HtmlBody, InlineImage, Message};

/// An outgoing message before it is encoded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// One of the user's own addresses; `None` is the main one of the account.
    pub from: Option<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    /// They get the message, and nobody else learns of it.
    pub bcc: Vec<Address>,
    pub subject: String,
    /// What the user wrote, as text, without signature and original.
    pub body: String,
    /// The same with its formatting. `body` stays the version for programs
    /// that show no HTML.
    pub html: Option<HtmlBody>,
    /// `None` takes the signature of the sender, an empty text takes none.
    pub signature: Option<String>,
    /// The message that is quoted or forwarded, below the signature.
    pub original: Option<Original>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub files: Vec<AttachedFile>,
}

/// An earlier message inside a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Original {
    /// Below an answer, marked as a quotation.
    Quoted(OriginalText),
    /// Forwarded in the text. Its attachments are `Draft::files`.
    Forwarded(OriginalText),
    /// Forwarded whole, as a file that mail programs open as a message.
    Attached(AttachedFile),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OriginalText {
    /// The line or the header block above it, in the language of the user.
    pub intro: String,
    pub text: String,
    /// The design with its pictures, unless the user forwards text only.
    pub html: Option<HtmlBody>,
}

/// A large part of a draft. It is stored apart from the text, which is saved
/// far more often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftFile {
    pub role: DraftFileRole,
    /// The file name, or the content id of a picture.
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftFileRole {
    /// One of `Draft::files`.
    Attached,
    /// A picture of `Draft::html`.
    Picture,
    /// A picture of the design in `Draft::original`.
    OriginalPicture,
    /// The whole message of `Original::Attached`.
    OriginalMessage,
}

impl Draft {
    /// Addresses everyone in the conversation except the sender.
    pub fn reply_to(message: &Message, owner: &str, body: impl Into<String>) -> Self {
        let mut to: Vec<Address> = Vec::new();
        for person in std::iter::once(&message.from).chain(&message.recipients) {
            if !person.is(owner) && !to.iter().any(|known| known.is(&person.email)) {
                to.push(person.clone());
            }
        }
        if to.is_empty() {
            to.push(message.from.clone());
        }
        let subject = if message.subject.to_lowercase().starts_with("re:") {
            message.subject.clone()
        } else {
            format!("Re: {}", message.subject)
        };
        let mut references = message.references.clone();
        references.push(message.rfc_id.clone());
        Self {
            to,
            subject,
            body: body.into(),
            in_reply_to: Some(message.rfc_id.clone()),
            references,
            ..Self::default()
        }
    }
}

impl Draft {
    /// Everybody who gets the message.
    pub fn recipients(&self) -> impl Iterator<Item = &Address> {
        self.to.iter().chain(&self.cc).chain(&self.bcc)
    }

    /// Takes out every file and picture. What stays is the text, and
    /// `put_files` makes the draft whole again.
    pub fn take_files(&mut self) -> Vec<DraftFile> {
        let mut files = Vec::new();
        for file in self.files.drain(..) {
            files.push(DraftFile {
                role: DraftFileRole::Attached,
                name: file.name,
                data: file.data,
            });
        }
        if let Some(html) = &mut self.html {
            files.extend(take_pictures(html, DraftFileRole::Picture));
        }
        match &mut self.original {
            Some(Original::Attached(message)) => files.push(DraftFile {
                role: DraftFileRole::OriginalMessage,
                name: message.name.clone(),
                data: std::mem::take(&mut message.data),
            }),
            Some(Original::Quoted(text) | Original::Forwarded(text)) => {
                if let Some(html) = &mut text.html {
                    files.extend(take_pictures(html, DraftFileRole::OriginalPicture));
                }
            }
            None => {}
        }
        files
    }

    /// A file whose place is gone, because the text changed meanwhile, is left
    /// out.
    pub fn put_files(&mut self, files: impl IntoIterator<Item = DraftFile>) {
        for DraftFile { role, name, data } in files {
            match (role, &mut self.original) {
                (DraftFileRole::Attached, _) => self.files.push(AttachedFile { name, data }),
                (DraftFileRole::Picture, _) => put_picture(self.html.as_mut(), name, data),
                (
                    DraftFileRole::OriginalPicture,
                    Some(Original::Quoted(text) | Original::Forwarded(text)),
                ) => put_picture(text.html.as_mut(), name, data),
                (DraftFileRole::OriginalMessage, Some(Original::Attached(message))) => {
                    message.data = data;
                }
                _ => {}
            }
        }
    }
}

fn take_pictures(html: &mut HtmlBody, role: DraftFileRole) -> impl Iterator<Item = DraftFile> {
    std::mem::take(&mut html.images)
        .into_iter()
        .map(move |picture| DraftFile {
            role,
            name: picture.content_id,
            data: picture.data,
        })
}

fn put_picture(html: Option<&mut HtmlBody>, content_id: String, data: Vec<u8>) {
    if let Some(html) = html {
        html.images.push(InlineImage { content_id, data });
    }
}
