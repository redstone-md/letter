use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use serde::{Deserialize, Serialize};

use super::{address::Address, folder::FolderId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub size: u64,
}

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

/// A message parsed from its source, not yet stored.
#[derive(Debug, Clone, PartialEq)]
pub struct IncomingMessage {
    pub rfc_id: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub from: Address,
    pub recipients: Vec<Address>,
    pub subject: String,
    pub sent_at: DateTime<Utc>,
    pub body: String,
    pub html: Option<HtmlBody>,
    pub attachments: Vec<Attachment>,
    pub is_mailing_list: bool,
    /// The receiving server already marked the message as spam.
    pub flagged_as_spam: bool,
}

/// What the server and the spam filter know beyond the message itself.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MessageState {
    /// `None` while a sent or moved message waits for the server's copy.
    pub uid: Option<u32>,
    pub seen: bool,
    pub flagged: bool,
    pub spam_score: f32,
    /// Only the beginning of a large message is here so far. Its attachments
    /// may be missing or cut off.
    pub is_partial: bool,
}

/// The part of a message that lists need.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageSummary {
    pub id: MessageId,
    pub account: AccountId,
    pub folder: FolderId,
    pub thread_key: String,
    pub from: Address,
    pub subject: String,
    pub preview: String,
    pub sent_at: DateTime<Utc>,
    pub state: MessageState,
    pub outgoing: bool,
    pub has_attachments: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: MessageId,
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
    pub state: MessageState,
    pub outgoing: bool,
    pub attachments: Vec<Attachment>,
    /// `MailStore::html` returns the designed version.
    pub has_html: bool,
}
