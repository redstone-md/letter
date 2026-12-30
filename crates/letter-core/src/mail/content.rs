use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{
    address::Address,
    calendar::{CalendarPart, MeetingNote},
    text::{Alternative, AlternativeKind, TextPart},
    trace::TraceLine,
};

/// Everything a message says, read from its bytes and nothing else.
///
/// The parser of `letter-mail` fills it, `mail.db` keeps it, and the rules of
/// `letter-attention` read it. What the mailbox knows (flags, folder, arrival)
/// is not part of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MessageContent {
    /// Without angle brackets; `None` when the sender gave no id.
    pub message_id: Option<String>,
    /// `MessageKey::digest` of the header block when `message_id` is `None`.
    pub header_digest: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    /// More than one entry makes the sender contradicted.
    pub from: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    /// `Delivered-To` and `X-Original-To`, lowercase.
    pub delivered_to: Vec<String>,
    pub subject: String,
    /// The `Date` header as it stands, also when it is absurd.
    pub written_at: Option<DateTime<Utc>>,
    /// Top to bottom.
    pub trace: Vec<TraceLine>,
    pub bulk: BulkMarks,
    /// `Auto-Submitted`, lowercase, when present.
    pub auto_submitted: Option<String>,
    /// `Precedence`, lowercase, when present.
    pub precedence: Option<String>,
    /// Set for a bounce (`multipart/report` with a delivery status).
    pub failure: Option<DeliveryFailure>,
    /// At most one of each kind, plain before HTML.
    pub alternatives: Vec<Alternative>,
    /// Pictures shown in the text are left out. The position is the index
    /// that `MimeParser::attached_file` takes.
    pub attachments: Vec<Attachment>,
    /// Pictures that the page shows itself.
    pub embedded: Vec<Attachment>,
    pub calendar: Vec<CalendarPart>,
    /// One for each event, also for single dates that `calendar` leaves out.
    /// Mail that was stored by older programs has none.
    pub meetings: Vec<MeetingNote>,
    pub protection: Protection,
    /// What was not read. Not empty means: never Quiet, never ordinary.
    pub gaps: Vec<Gap>,
    /// The receiving server already marked the message as spam.
    pub flagged_as_spam: bool,
    /// What the attached documents say. It is read later than the message, so
    /// it is empty until then; `mail.db` keeps it apart from the rest.
    #[serde(skip)]
    pub file_texts: Vec<FileText>,
}

/// The text of an attached file, without its layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileText {
    /// The position in `MessageContent::attachments`.
    pub index: usize,
    pub name: String,
    /// It ends where Letter stopped reading; `Gap::File` says so then.
    pub text: String,
}

/// Signs of mail that went to many people.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BulkMarks {
    pub list_id: Option<String>,
    /// `List-Unsubscribe`, as written.
    pub unsubscribe: Option<String>,
    /// `List-Unsubscribe-Post` allows one click (RFC 8058).
    pub is_one_click: bool,
}

/// Which message did not arrive, as far as the report says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryFailure {
    /// Message-ID of the returned message, without angle brackets.
    pub message_id: Option<String>,
    pub recipient: Option<String>,
    /// The enhanced status code, such as `5.1.1`.
    pub status: String,
    /// The answer of the refusing server.
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub size: u64,
    /// Lowercase, such as `application/pdf`; empty when unknown.
    #[serde(default)]
    pub media_type: String,
}

impl Attachment {
    /// Files that only prove who wrote the message.
    pub fn is_signature(&self) -> bool {
        matches!(
            self.media_type.as_str(),
            "application/pkcs7-signature"
                | "application/x-pkcs7-signature"
                | "application/pgp-signature"
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protection {
    #[default]
    None,
    /// Signed with PGP or S/MIME; the signature is not checked.
    Signed,
    /// Only the headers can be read.
    Encrypted,
}

/// A part of the message that Letter did not read.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gap {
    /// Only the headers are here so far.
    TextMissing,
    /// The beginning and perhaps the end of the text are here.
    MiddleMissing,
    /// The message was cut at the reading limit; later parts are unknown.
    Cut,
    /// The content of a file, by its name.
    File(String),
    Encrypted,
    /// A calendar part that breaks the format.
    BrokenCalendar,
    /// More parts, levels or sentences than Letter examines.
    TooLarge,
    /// The bytes could not be understood as a message.
    Unreadable,
}

impl MessageContent {
    /// The visible sender. A message without one still has to be listed.
    pub fn sender(&self) -> Address {
        self.from
            .first()
            .cloned()
            .unwrap_or_else(|| Address::new("", "unknown"))
    }

    /// Everybody in To and Cc.
    pub fn recipients(&self) -> impl Iterator<Item = &Address> {
        self.to.iter().chain(&self.cc)
    }

    /// Whether the message went to many people.
    pub fn is_bulk(&self) -> bool {
        self.bulk.list_id.is_some()
            || self.bulk.unsubscribe.is_some()
            || matches!(self.precedence.as_deref(), Some("bulk" | "list" | "junk"))
    }

    pub fn alternative(&self, kind: AlternativeKind) -> Option<&Alternative> {
        self.alternatives.iter().find(|part| part.kind == kind)
    }

    /// The text that positions in a `SourceRange` count in.
    pub fn text_of(&self, part: TextPart) -> Option<&str> {
        let kind = match part {
            TextPart::Subject => return Some(&self.subject),
            TextPart::Plain => AlternativeKind::Plain,
            TextPart::Html => AlternativeKind::Html,
        };
        self.alternative(kind).map(|part| part.text.as_str())
    }
}
