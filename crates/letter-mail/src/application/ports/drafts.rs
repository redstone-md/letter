use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{MessageKey, PortError};

use crate::domain::{
    draft::{Draft, DraftFile},
    stored_draft::{DraftCopies, DraftId, DraftSummary, ServerCopy, StoredDraft, WaitingDraft},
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

    /// `create` for a draft that a server has already. `copy` is the version to
    /// replace with the next upload; `None` leaves that version alone.
    fn adopt(
        &self,
        at: DateTime<Utc>,
        account: &AccountId,
        answers: Option<&MessageKey>,
        draft: &Draft,
        copy: Option<&ServerCopy>,
    ) -> Result<DraftId, PortError>;

    /// Replaces the account and everything but the files. The same content
    /// again is no change. A later change always gets a later moment, also when
    /// the clock was set back.
    fn save(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        account: &AccountId,
        draft: &Draft,
    ) -> Result<(), PortError>;

    /// Replaces the files, as `Draft::take_files` gives them, with the same
    /// rules as `save`.
    fn save_files(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        files: &[DraftFile],
    ) -> Result<(), PortError>;

    /// With its files, also when it is discarded.
    fn draft(&self, id: DraftId) -> Result<Option<StoredDraft>, PortError>;

    /// All that are not discarded, the one changed last first.
    fn drafts(&self) -> Result<Vec<DraftSummary>, PortError>;

    fn answering(&self, message: &MessageKey) -> Result<Option<DraftId>, PortError>;

    /// Drafts of an account that changed since their last upload. Empty ones
    /// that were never uploaded are left out.
    fn waiting(&self, account: &AccountId) -> Result<Vec<WaitingDraft>, PortError>;

    /// Every draft that has copies on a server, discarded ones as well.
    fn copies(&self) -> Result<Vec<DraftCopies>, PortError>;

    /// Notes a copy before its upload, and again with its place afterwards. A
    /// Message-ID that another draft had passes to this one.
    fn save_copy(&self, id: DraftId, copy: &ServerCopy) -> Result<(), PortError>;

    /// The server no longer has this version.
    fn remove_copy(&self, account: &AccountId, rfc_id: &str) -> Result<(), PortError>;

    /// Hides a draft that was sent or thrown away, at once.
    fn discard(&self, id: DraftId, at: DateTime<Utc>) -> Result<(), PortError>;

    /// Brings a discarded draft back, for undo. False when it is gone.
    fn restore(&self, id: DraftId) -> Result<bool, PortError>;

    /// Deletes drafts that were discarded before `settled` and have no copies
    /// left, and those before `abandoned` in any case: their server may never
    /// come back.
    fn clean_up(
        &self,
        settled: DateTime<Utc>,
        abandoned: DateTime<Utc>,
    ) -> Result<usize, PortError>;
}
