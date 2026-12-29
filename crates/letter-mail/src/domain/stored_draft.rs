use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{Address, MessageKey};

use super::{
    draft::{Draft, DraftFileRole, Original},
    message::MessageSummary,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DraftId(pub i64);

/// All files of a draft together that travel to the server before it is sent.
pub const LARGEST_UPLOAD: usize = 1024 * 1024;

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
    /// `changed_at` of the last version that reached the server of `account`.
    /// It stays when that copy disappears there: a draft that somebody deleted
    /// on another device comes back only with a change.
    pub uploaded_at: Option<DateTime<Utc>>,
    /// Sent or thrown away; it is still here for undo and for its copies.
    pub discarded_at: Option<DateTime<Utc>>,
    /// Usually one. A second one is an older version that is still to be
    /// removed, or a newer one whose upload was not confirmed. The oldest first.
    pub copies: Vec<ServerCopy>,
}

impl StoredDraft {
    /// Attached files that stay on this computer until the draft is sent.
    pub fn files_kept_here(&self) -> impl Iterator<Item = &str> {
        let mut allowance = UploadAllowance::default();
        let mut names = Vec::new();
        for file in &self.content.files {
            if !allowance.takes(file.data.len()) {
                names.push(file.name.as_str());
            }
        }
        // In the order of `Draft::take_files`, which decides what travels.
        for picture in self.content.html.iter().flat_map(|html| &html.images) {
            allowance.takes(picture.data.len());
        }
        if let Some(Original::Attached(message)) = &self.content.original
            && !allowance.takes(message.data.len())
        {
            names.push(message.name.as_str());
        }
        names.into_iter()
    }
}

/// Decides which files go to the server with a draft: in their order, as long as
/// they fit. The same rule speaks to the user and to the server.
#[derive(Debug)]
struct UploadAllowance(usize);

impl Default for UploadAllowance {
    fn default() -> Self {
        Self(LARGEST_UPLOAD)
    }
}

impl UploadAllowance {
    fn takes(&mut self, size: usize) -> bool {
        let rest = self.0.checked_sub(size);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }
}

/// The draft as the server gets it, without what is too large.
pub(crate) fn for_server(mut draft: Draft) -> Draft {
    let mut allowance = UploadAllowance::default();
    let (travelling, staying): (Vec<_>, Vec<_>) = draft
        .take_files()
        .into_iter()
        .partition(|file| allowance.takes(file.data.len()));
    // Without its bytes, a forwarded message would be an empty file.
    if staying
        .iter()
        .any(|file| file.role == DraftFileRole::OriginalMessage)
    {
        draft.original = None;
    }
    draft.put_files(travelling);
    draft
}

/// A draft whose text the server does not have yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitingDraft {
    pub id: DraftId,
    pub changed_at: DateTime<Utc>,
}

/// One version of a draft on a server. Each upload has a Message-ID of its own,
/// written down before it begins, so that every version can be found and
/// removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCopy {
    /// Where it was uploaded. The draft may have moved to another account since.
    pub account: AccountId,
    /// Without angle brackets.
    pub rfc_id: String,
    /// The folder as the server spells it.
    pub folder: String,
    /// The numbering and the number from `APPENDUID`; `None` until the server
    /// confirmed the upload.
    pub place: Option<(u32, u32)>,
    /// `StoredDraft::changed_at` of this version.
    pub changed_at: DateTime<Utc>,
    /// Of its bytes. Other programs may keep the Message-ID when they save
    /// their own version, which must not be taken for this one.
    pub digest: String,
}

/// Every copy of one draft, in all accounts, the oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftCopies {
    pub draft: DraftId,
    pub discarded_at: Option<DateTime<Utc>>,
    pub copies: Vec<ServerCopy>,
}

impl DraftCopies {
    /// Copies that have to go: those before the newest one that the server
    /// confirmed, or all of a draft that was discarded up to this moment.
    pub fn outdated(&self, discarded_until: DateTime<Utc>) -> &[ServerCopy] {
        match self.discarded_at {
            Some(at) if at <= discarded_until => &self.copies,
            Some(_) => &[],
            None => {
                let newest = self.copies.iter().rposition(|copy| copy.place.is_some());
                &self.copies[..newest.unwrap_or_default()]
            }
        }
    }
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

/// An entry of the Drafts list.
#[derive(Debug, Clone, PartialEq)]
pub enum ListedDraft {
    Here(DraftSummary),
    /// Another program put it into the Drafts folder, with whom it is for.
    /// `Drafts::adopt` opens it.
    Elsewhere(MessageSummary, Vec<Address>),
}

impl ListedDraft {
    pub fn changed_at(&self) -> DateTime<Utc> {
        match self {
            Self::Here(draft) => draft.changed_at,
            Self::Elsewhere(message, _) => message.sent_at,
        }
    }
}

/// What a round of `Drafts::run` found out and the user should know, once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftNews {
    /// The server cannot replace drafts safely (no `UIDPLUS`). All drafts of
    /// this account stay on this computer.
    AccountKeepsNone(AccountId),
    /// The server refused this version, which stays on this computer.
    Refused { draft: DraftId, reason: String },
    /// Another program changed, sent or deleted the copy. This version stays,
    /// and what the other program saved stands beside it in the list.
    CopyGone(DraftId),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftReport {
    pub news: Vec<DraftNews>,
    /// Drafts were brought to the server, so lists look different.
    pub has_uploaded: bool,
    /// When there is something to do again without a further change.
    pub next: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::message::AttachedFile;

    #[test]
    fn a_large_forwarded_message_is_named_among_the_files_kept_here() {
        let file = |name: &str, size| AttachedFile {
            name: name.into(),
            data: vec![0; size],
        };
        let at = DateTime::UNIX_EPOCH;
        let content = Draft {
            files: vec![file("small.txt", 10), file("large.pdf", LARGEST_UPLOAD)],
            original: Some(Original::Attached(file("report.eml", LARGEST_UPLOAD))),
            ..Draft::default()
        };
        let stored = StoredDraft {
            id: DraftId(1),
            account: AccountId::from_address("me@example.com"),
            content: content.clone(),
            answers: None,
            changed_at: at,
            uploaded_at: None,
            discarded_at: None,
            copies: Vec::new(),
        };

        let kept: Vec<_> = stored.files_kept_here().collect();

        assert_eq!(kept, ["large.pdf", "report.eml"]);
        let travelling = for_server(content).take_files();
        assert_eq!(travelling.len(), 1);
    }
}
