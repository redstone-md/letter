//! Attached files and attached messages.

use lettre::message::{
    Attachment, Body, MultiPart, SinglePart,
    header::{ContentTransferEncoding, ContentType},
};

use super::{body::Text, invalid, original::without_blind_copies};
use crate::domain::{
    draft::{Draft, Original},
    error::MailError,
    message::AttachedFile,
};

const MESSAGE: &str = "message/rfc822";
const UNKNOWN: &str = "application/octet-stream";
const MESSAGE_ENDING: &str = ".eml";
/// The longest line that a server has to accept, without its end.
const LONGEST_LINE: usize = 998;

pub(super) struct Files {
    parts: Vec<SinglePart>,
    has_eight_bits: bool,
}

impl Files {
    pub fn of(draft: &Draft) -> Result<Option<Self>, MailError> {
        let original = match &draft.original {
            Some(Original::Attached(message)) if !message.data.is_empty() => Some(AttachedFile {
                name: message_name(&message.name),
                data: without_blind_copies(&message.data),
            }),
            _ => None,
        };
        let mut files = Self {
            parts: Vec::new(),
            has_eight_bits: false,
        };
        for file in original.iter().chain(&draft.files) {
            files.add(file)?;
        }
        Ok((!files.parts.is_empty()).then_some(files))
    }

    pub fn below(self, text: Text) -> MultiPart {
        let mixed = MultiPart::mixed();
        let mixed = if self.has_eight_bits {
            mixed.header(ContentTransferEncoding::EightBit)
        } else {
            mixed
        };
        let mixed = match text {
            Text::Plain(text) => mixed.singlepart(text),
            Text::Designed(text) => mixed.multipart(text),
        };
        self.parts.into_iter().fold(mixed, MultiPart::singlepart)
    }

    fn add(&mut self, file: &AttachedFile) -> Result<(), MailError> {
        let guessed = mime_guess::from_path(&file.name).first_or_octet_stream();
        let mut kind = guessed.essence_str();
        let mut plain = None;
        if is_message(&file.name) {
            // A message may not be packed (RFC 2046, 5.2.1). One that cannot
            // travel as it is goes as a file of unknown kind; its ending still
            // opens it, and no byte of it changes.
            plain = unpacked(&file.data);
            kind = if plain.is_some() { MESSAGE } else { UNKNOWN };
        } else if kind.starts_with("message/") || kind.starts_with("multipart/") {
            // Saved web pages (.mht) count as messages, and base64 is not
            // allowed for them.
            kind = UNKNOWN;
        }
        let body = match plain {
            Some(encoding) => {
                self.has_eight_bits |= encoding == ContentTransferEncoding::EightBit;
                Body::dangerous_pre_encoded(file.data.clone(), encoding)
            }
            // Bytes travel as base64, so text files arrive unchanged.
            None => Body::new_with_encoding(file.data.clone(), ContentTransferEncoding::Base64)
                .map_err(|_| invalid(format!("\"{}\" cannot be encoded", file.name)))?,
        };
        let kind = ContentType::parse(kind).map_err(invalid)?;
        self.parts
            .push(Attachment::new(file.name.clone()).body(body, kind));
        Ok(())
    }
}

fn is_message(name: &str) -> bool {
    let start = name.len().saturating_sub(MESSAGE_ENDING.len());
    name.get(start..)
        .is_some_and(|ending| ending.eq_ignore_ascii_case(MESSAGE_ENDING))
}

fn message_name(given: &str) -> String {
    if is_message(given) {
        given.to_owned()
    } else {
        format!("{given}{MESSAGE_ENDING}")
    }
}

/// How the bytes can travel without being packed, if they can.
fn unpacked(data: &[u8]) -> Option<ContentTransferEncoding> {
    let mut lines = data.split(|byte| *byte == b'\n').peekable();
    while let Some(line) = lines.next() {
        let line = if lines.peek().is_some() {
            line.strip_suffix(b"\r")?
        } else {
            line
        };
        if line.len() > LONGEST_LINE || line.iter().any(|byte| matches!(byte, 0 | b'\r')) {
            return None;
        }
    }
    Some(if data.is_ascii() {
        ContentTransferEncoding::SevenBit
    } else {
        ContentTransferEncoding::EightBit
    })
}
