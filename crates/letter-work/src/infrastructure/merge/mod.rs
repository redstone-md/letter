//! Adds the work of another computer to the work of this one.
//!
//! The other file is attached as `stage`. `foreign` made it, so its tables are
//! ours and its values were read. Numbers differ between the two, so every row
//! gets a new one, and what names a row is changed with it. Where both know the
//! same thing, the later word of the user counts. Adding a file twice adds
//! nothing the second time.

mod cases;
mod decisions;
mod jobs;
mod letters;
mod newsletters;
mod people;
mod rows;
mod senders;
mod views;

use std::path::Path;

use rusqlite::{Connection, Transaction, TransactionBehavior};

pub use self::letters::QueuedLetter;
use self::{
    cases::merge_cases, decisions::merge_decisions, jobs::merge_jobs, letters::merge_letters,
    newsletters::merge_newsletters, people::merge_people, senders::merge_senders,
    views::merge_views,
};
use crate::{error::WorkError, store::WorkStore};

/// What came from the other computer and was not here yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddedWork {
    pub cases: usize,
    /// Cases that were here and went on over there.
    pub continued_cases: usize,
    /// Everything the user decided, taken back or not.
    pub decisions: usize,
    /// Texts and newsletters with an approval among the decisions.
    pub approvals: usize,
    pub organisations: usize,
    /// Addresses of the address book.
    pub addresses: usize,
    /// Drafts, with the letters of `queued`.
    pub drafts: usize,
    /// Letters that were waiting to go out. They are drafts here.
    pub queued: Vec<QueuedLetter>,
    /// Newsletters the user left or wanted to leave.
    pub newsletters: usize,
    /// Searches the user kept.
    pub views: usize,
}

impl WorkStore {
    /// What `add_work` would add. Others who write wait for it.
    pub(crate) fn try_work(&self, stage: &Path) -> Result<AddedWork, WorkError> {
        self.with_stage(stage, |work| {
            // Goes out of scope without a commit, which takes it all back.
            let trial = Transaction::new_unchecked(work, TransactionBehavior::Immediate)?;
            merge(&trial)
        })
    }

    /// Adds the work in `stage` together with what `finish` writes elsewhere:
    /// when either fails, nothing is added.
    pub(crate) fn add_work<T, E: From<WorkError>>(
        &self,
        stage: &Path,
        finish: impl FnOnce(AddedWork) -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_stage(stage, |work| {
            let adding = Transaction::new_unchecked(work, TransactionBehavior::Immediate)
                .map_err(WorkError::from)?;
            let added = merge(&adding)?;
            let finished = finish(added)?;
            adding.commit().map_err(WorkError::from)?;
            Ok(finished)
        })
    }

    fn with_stage<T, E: From<WorkError>>(
        &self,
        stage: &Path,
        change: impl FnOnce(&Connection) -> Result<T, E>,
    ) -> Result<T, E> {
        if let Some(needed) = self.needed_program() {
            return Err(WorkError::ReadOnly {
                needed: needed.to_owned(),
            }
            .into());
        }
        let writer = self.writer.lock();
        let writer = writer.borrow();
        let stage = stage
            .to_str()
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidFilename))
            .map_err(WorkError::from)?;
        writer
            .execute("ATTACH ?1 AS stage", [stage])
            .map_err(WorkError::from)?;
        let result = change(&writer);
        if let Err(error) = writer.execute_batch("DETACH stage") {
            tracing::warn!(%error, "the imported file stays open until the next start");
        }
        self.written_beside();
        result
    }
}

fn merge(work: &Connection) -> Result<AddedWork, WorkError> {
    let mut added = AddedWork::default();
    merge_senders(work, &mut added)?;
    merge_cases(work, &mut added)?;
    merge_decisions(work, &mut added)?;
    merge_letters(work, &mut added)?;
    merge_newsletters(work, &mut added)?;
    merge_views(work, &mut added)?;
    merge_jobs(work)?;
    merge_people(work, &mut added)?;
    rows::forget_numbers(work)?;
    Ok(added)
}
