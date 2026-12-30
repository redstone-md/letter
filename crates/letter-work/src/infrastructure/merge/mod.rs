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
mod organisations;
mod people;
mod rows;
mod senders;
mod views;

use std::path::Path;

use rusqlite::{Connection, Transaction, TransactionBehavior};

use self::{
    cases::merge_cases, decisions::merge_decisions, jobs::merge_jobs, letters::merge_letters,
    newsletters::merge_newsletters, organisations::merge_organisations, people::merge_people,
    senders::merge_senders, views::merge_views,
};
pub use self::{letters::QueuedLetter, organisations::OrganisationAccess};
use super::foreign::tables;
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
    /// New ones. What the import would change about those here needs consent:
    /// `Access::Organisation`.
    pub organisations: usize,
    /// Addresses of the address book.
    pub addresses: usize,
    /// Drafts, with the letters of `queued`.
    pub drafts: usize,
    /// Letters that were waiting to go out. They are drafts here.
    pub queued: Vec<QueuedLetter>,
    /// Letters that went out over there, for the journal.
    pub sent: usize,
    /// Mail that was saved from a server that deletes it.
    pub kept: usize,
    /// Mail whose sender and kind are known without reading it again.
    pub mails: usize,
    /// Newsletters the user left or wanted to leave.
    pub newsletters: usize,
    /// Searches the user kept.
    pub views: usize,
    /// Entries of all other tables, such as the messages of a case, dates to
    /// come back, alerts, the journal of marks and moves, and own servers. It is
    /// counted from the tables themselves, so nothing comes in silence.
    pub rest: usize,
}

/// What one merge did.
pub(crate) struct Merged {
    pub added: AddedWork,
    /// What only comes with consent, whether it was given or not.
    pub organisations: Vec<OrganisationAccess>,
}

impl WorkStore {
    /// What `add_work` would add. Others who write wait for it.
    pub(crate) fn try_work(&self, stage: &Path) -> Result<Merged, WorkError> {
        self.with_stage(stage, |work| {
            // Goes out of scope without a commit, which takes it all back.
            let trial = Transaction::new_unchecked(work, TransactionBehavior::Immediate)?;
            merge(&trial, false)
        })
    }

    /// Adds the work in `stage`, with what needs consent when there is one, together with what `finish` writes elsewhere:
    /// when either fails, nothing is added.
    pub(crate) fn add_work<T, E: From<WorkError>>(
        &self,
        stage: &Path,
        has_consent: bool,
        finish: impl FnOnce(AddedWork) -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_stage(stage, |work| {
            let adding = Transaction::new_unchecked(work, TransactionBehavior::Immediate)
                .map_err(WorkError::from)?;
            let added = merge(&adding, has_consent)?.added;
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

fn merge(work: &Connection, has_consent: bool) -> Result<Merged, WorkError> {
    let before = count_rest(work)?;
    let mut added = AddedWork::default();
    let organisations = merge_organisations(work, has_consent, &mut added)?;
    merge_senders(work, &mut added)?;
    merge_cases(work, &mut added)?;
    merge_decisions(work, &mut added)?;
    merge_letters(work, &mut added)?;
    merge_newsletters(work, &mut added)?;
    merge_views(work, &mut added)?;
    merge_jobs(work)?;
    merge_people(work, &mut added)?;
    rows::forget_numbers(work)?;
    added.rest = count_rest(work)?.saturating_sub(before);
    Ok(Merged {
        added,
        organisations,
    })
}

/// Tables that `AddedWork` counts one by one, or that others are made of.
const COUNTED: &[&str] = &[
    "approvals",
    "cases",
    "decisions",
    "drafts",
    "kept",
    "mail_counts",
    "names",
    "observations",
    "organisation_domains",
    "organisations",
    "outbox",
    "people",
    "person_addresses",
    "unsubscribed",
    "views",
];

/// The rows of every other table, also of one that a later layout adds.
fn count_rest(work: &Connection) -> Result<usize, WorkError> {
    let mut count = 0;
    for table in tables(work)? {
        if !COUNTED.contains(&table.as_str()) {
            let sql = format!("SELECT COUNT(*) FROM main.\"{table}\"");
            count += work.query_row(&sql, [], |row| row.get::<_, u32>(0))?;
        }
    }
    Ok(usize::try_from(count).unwrap_or(usize::MAX))
}
