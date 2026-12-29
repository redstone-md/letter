use std::sync::Arc;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{
    Address, Arrival, Attachment, Gap, MessageContent, MessageKey, Place, SignatureCheck,
};

use super::folder::{FolderId, FolderRole};

/// The row of a message in `mail.db`. It is valid until that file is rebuilt;
/// anything that must last holds a `MessageKey`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageId(pub i64);

/// A file on its way to or from a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedFile {
    pub name: String,
    pub data: Vec<u8>,
}

/// A picture that travels inside the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineImage {
    /// The name the HTML refers to as `cid:…`.
    pub content_id: String,
    pub data: Vec<u8>,
}

/// The designed version of a message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HtmlBody {
    pub markup: String,
    pub images: Vec<InlineImage>,
}

/// How much of a message has been read from the server. Later steps know more,
/// so a message only ever moves upwards.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ReadStage {
    /// The headers alone.
    Headers,
    /// The headers and the beginning of the first text part, perhaps with its
    /// end; whole lines only.
    Excerpt,
    /// The beginning of a message above the reading limit. Attachments may be
    /// missing or cut off.
    Cut,
    #[default]
    Complete,
}

impl ReadStage {
    const ALL: [Self; 4] = [Self::Headers, Self::Excerpt, Self::Cut, Self::Complete];

    pub(crate) fn code(self) -> i64 {
        self as i64
    }

    /// An unknown number means that the message has to be read again.
    pub(crate) fn from_code(code: i64) -> Self {
        Self::ALL
            .into_iter()
            .find(|stage| stage.code() == code)
            .unwrap_or(Self::Headers)
    }
}

/// A message parsed from its source, not yet stored.
#[derive(Debug, Clone, PartialEq)]
pub struct IncomingMessage {
    /// The Message-ID, or a made-up one, so that threads always have a name.
    pub rfc_id: String,
    /// The date shown beside the message: its `Date`, else its arrival, else
    /// the moment it was read. A `Date` that is far older than a trustworthy
    /// arrival comes from a clock that was never set and gives way to it. Lists follow the arrival, when it is known.
    /// Rules use `arrival` and `content.written_at`.
    pub sent_at: DateTime<Utc>,
    pub arrival: Arrival,
    /// The text the reader shows when there is no design: the plain version,
    /// or the words of the HTML version.
    pub body: String,
    pub html: Option<HtmlBody>,
    pub content: MessageContent,
}

impl IncomingMessage {
    /// Stands for a message that a folder lists and the server cannot deliver,
    /// so that the user learns of it. `name` tells it from every other one.
    pub(crate) fn unreadable(name: &str) -> Self {
        let digest = MessageKey::digest(name.as_bytes());
        Self {
            rfc_id: format!("{digest}.unreadable"),
            sent_at: Utc::now(),
            arrival: Arrival::default(),
            body: String::new(),
            html: None,
            content: MessageContent {
                header_digest: digest,
                gaps: vec![Gap::Unreadable],
                ..MessageContent::default()
            },
        }
    }
}

/// What the server knows beyond the message itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessageState {
    /// `None` while a sent or moved message waits for the server's copy, and
    /// for a kept message that the server no longer has.
    pub uid: Option<u32>,
    /// Gmail's `X-GM-MSGID`.
    pub gmail_id: Option<u64>,
    pub seen: bool,
    pub flagged: bool,
    pub stage: ReadStage,
}

impl MessageState {
    /// The rest is still on the server.
    pub fn is_partial(&self) -> bool {
        self.stage != ReadStage::Complete
    }
}

/// The part of a message that lists need.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageSummary {
    pub id: MessageId,
    pub key: MessageKey,
    pub account: AccountId,
    pub folder: FolderId,
    pub thread_key: String,
    pub from: Address,
    pub subject: String,
    pub preview: String,
    pub sent_at: DateTime<Utc>,
    pub arrival: Arrival,
    pub state: MessageState,
    pub place: Place,
    pub outgoing: bool,
    pub has_attachments: bool,
}

/// An address that sends newsletters or the like, with what became of its mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkSender {
    pub address: String,
    pub mails: u32,
    /// Of these, how many the user has read.
    pub opened: u32,
    pub newest: MessageId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: MessageId,
    pub key: MessageKey,
    pub account: AccountId,
    pub folder: FolderId,
    pub rfc_id: String,
    pub references: Vec<String>,
    pub thread_key: String,
    pub chat_key: String,
    pub from: Address,
    pub recipients: Vec<Address>,
    pub subject: String,
    pub body: String,
    pub sent_at: DateTime<Utc>,
    pub arrival: Arrival,
    pub state: MessageState,
    pub place: Place,
    pub outgoing: bool,
    pub attachments: Vec<Attachment>,
    /// `MailStore::html` returns the designed version.
    pub has_html: bool,
}

impl Message {
    /// Whether there is something of it to read here, not only who wrote it
    /// and when.
    pub fn has_text_here(&self) -> bool {
        match self.state.stage {
            ReadStage::Headers => false,
            ReadStage::Excerpt | ReadStage::Cut => !self.body.trim().is_empty(),
            ReadStage::Complete => true,
        }
    }
}

/// A stored message as the analysis receives it. Everything in it comes from
/// `mail.db`, so the same message can be analysed again at any time.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMessage {
    pub id: MessageId,
    pub key: MessageKey,
    pub folder: FolderId,
    pub role: FolderRole,
    pub outgoing: bool,
    pub state: MessageState,
    pub arrival: Arrival,
    pub content: MessageContent,
    /// Other messages of the same thread in this account, oldest first.
    pub thread: Vec<ThreadMember>,
    /// The complete source, for checks that need every byte. It is here when
    /// the message has just been read whole and when the store keeps it;
    /// `Downloads::sources` brings it otherwise.
    pub raw: Option<Arc<[u8]>>,
    /// What the check on this computer found out before; `None` when it never
    /// looked at this message. `LocalSignatureCheck` reads and renews it.
    pub signatures: Option<Vec<SignatureCheck>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadMember {
    pub key: MessageKey,
    /// The user wrote it.
    pub outgoing: bool,
    pub sent_at: DateTime<Utc>,
    /// The message in question names it in `In-Reply-To` or `References`.
    pub is_ancestor: bool,
}
