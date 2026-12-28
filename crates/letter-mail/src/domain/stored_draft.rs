use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::MessageKey;

use super::draft::Draft;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DraftId(pub i64);

/// A draft that is written down, with its copies on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDraft {
    pub id: DraftId,
    pub account: AccountId,
    pub content: Draft,
    /// The message it answers or forwards. Its conversation opens this draft
    /// again instead of a new one.
    pub answers: Option<MessageKey>,
    pub changed_at: DateTime<Utc>,
    /// Usually one. A second one is an older version that is still to be
    /// removed, or a newer one whose upload was not confirmed. The oldest first.
    pub copies: Vec<ServerCopy>,
}

impl StoredDraft {
    /// Whether the text changed since the last upload began.
    pub fn is_newer_than_copies(&self) -> bool {
        self.copies
            .iter()
            .all(|copy| copy.changed_at < self.changed_at)
    }
}

/// One uploaded version of a draft. Each has a Message-ID of its own, written
/// down before the upload, so that every version can be found and removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCopy {
    /// Without angle brackets.
    pub rfc_id: String,
    /// The folder as the server spells it.
    pub folder: String,
    /// The numbering and the number from `APPENDUID`; `None` until the server
    /// confirmed the upload.
    pub place: Option<(u32, u32)>,
    /// `StoredDraft::changed_at` of the version that was uploaded.
    pub changed_at: DateTime<Utc>,
}

/// A row of the list of drafts, without files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftSummary {
    pub id: DraftId,
    pub account: AccountId,
    pub recipients: Vec<letter_core::Address>,
    pub subject: String,
    /// The beginning of the text.
    pub preview: String,
    pub answers: Option<MessageKey>,
    pub changed_at: DateTime<Utc>,
    /// No copy on the server is confirmed: "only here".
    pub is_only_here: bool,
    pub has_files: bool,
}
