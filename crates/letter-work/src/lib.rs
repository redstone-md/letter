//! `work.db`: what exists nowhere else. Cases, decisions, history, kept copies
//! and the health of the mailboxes. `Transfer` brings all of it to another
//! computer.
//!
//! It implements the ports of `letter-attention` and the `HealthLog` of
//! `letter-mail`. Neither of them knows this crate.

mod copies;
mod error;
mod infrastructure;
mod mending;
mod migrations;
mod recovery;
mod store;
mod transfer;
mod writing;

pub use error::WorkError;
pub use infrastructure::{
    early_drafts::{EarlyDraft, EarlyFields},
    job_journal::JobTrouble,
    merge::{AddedWork, QueuedLetter},
    snapshots::CaseSnapshot,
    streams::Repeated,
};
pub use recovery::Recovery;
pub use store::WorkStore;
pub use transfer::{
    Access, Exported, FolderState, Import, ImportChoices, ImportPreview, Imported, Transfer,
    TransferError,
};
