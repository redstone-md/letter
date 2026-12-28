use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{MessageKey, PortError};

use crate::domain::{
    draft::{Draft, DraftFile},
    stored_draft::{DraftId, DraftSummary, ServerCopy, StoredDraft},
};

/// Unfinished mail, on `work.db`. The text is saved seconds after each change,
/// so files are written apart from it, only when they change.
pub trait DraftStore: Send + Sync {
    /// Stores a new draft with its files.
    fn create(
        &self,
        at: DateTime<Utc>,
        account: &AccountId,
        answers: Option<&MessageKey>,
        draft: &Draft,
    ) -> Result<DraftId, PortError>;

    /// Replaces the account and everything but the files.
    fn save(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        account: &AccountId,
        draft: &Draft,
    ) -> Result<(), PortError>;

    /// Replaces the files, as `Draft::take_files` gives them.
    fn save_files(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        files: &[DraftFile],
    ) -> Result<(), PortError>;

    /// With its files.
    fn draft(&self, id: DraftId) -> Result<Option<StoredDraft>, PortError>;

    /// All that are not discarded, the one changed last first.
    fn drafts(&self) -> Result<Vec<DraftSummary>, PortError>;

    fn answering(&self, message: &MessageKey) -> Result<Option<DraftId>, PortError>;

    /// The draft that a message in the Drafts folder is a copy of, also when the
    /// draft is discarded.
    fn copy_of(&self, rfc_id: &str) -> Result<Option<DraftId>, PortError>;

    /// Notes a copy before its upload, and again with its place afterwards.
    fn save_copy(&self, id: DraftId, copy: &ServerCopy) -> Result<(), PortError>;

    /// The server no longer has this version.
    fn remove_copy(&self, rfc_id: &str) -> Result<(), PortError>;

    /// Hides a draft that was sent or thrown away, at once. It is deleted with
    /// its last copy, or now when it has none.
    fn discard(&self, id: DraftId, at: DateTime<Utc>) -> Result<(), PortError>;

    /// Brings a discarded draft back, for undo. False when it is gone.
    fn restore(&self, id: DraftId) -> Result<bool, PortError>;

    /// Discarded drafts whose copies the server still has.
    fn discarded(&self) -> Result<Vec<StoredDraft>, PortError>;
}
