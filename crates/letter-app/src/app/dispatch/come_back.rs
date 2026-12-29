//! What really comes back when jobs are taken back.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use letter_core::MessageKey;
use letter_mail::{ItemOutcome, JobId, JobLog, MailChange, MailError};

use super::{Dispatch, changes::JOBS};

/// How much of a change its undo restores.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Returned {
    pub back: u64,
    /// Deleted for ever by Letter after the change, so nothing brings it back.
    pub erased: u64,
}

impl Dispatch {
    /// What these jobs bring back, which take others back.
    pub fn returned(&self, undoing: &[JobId]) -> Result<Returned, MailError> {
        let mut returned = Returned::default();
        for job in self.known(undoing)? {
            let first = job.undo_of.map(|id| self.work.job(id)).transpose()?;
            let since = first.flatten().map_or(job.at, |first| first.at);
            let erased = self.erased_since(since)?;
            let lost = if erased.is_empty() {
                0
            } else {
                let messages = self.messages_of(job.id)?;
                messages.iter().filter(|key| erased.contains(key)).count() as u64
            };
            returned.erased += lost;
            returned.back += u64::from(job.tally.total).saturating_sub(lost);
        }
        Ok(returned)
    }

    /// Mail that servers erased because the user asked for it after a moment.
    pub(super) fn erased_since(
        &self,
        since: DateTime<Utc>,
    ) -> Result<HashSet<MessageKey>, MailError> {
        let mut erased = HashSet::new();
        for job in self.work.jobs(since, JOBS)? {
            if job.change != MailChange::Delete {
                continue;
            }
            let steps = JobLog::steps(self.work.as_ref(), job.id)?.into_iter();
            let items = steps.flat_map(|step| step.content.items);
            let gone =
                items.filter(|item| matches!(item.outcome, ItemOutcome::Done | ItemOutcome::Gone));
            erased.extend(gone.map(|item| item.key));
        }
        Ok(erased)
    }

    /// Messages that an undo did not find on the server any more, without those
    /// that Letter erased: the undo itself has told of them.
    pub(super) fn missed(&self, undoing: JobId) -> Result<u32, MailError> {
        let Some(job) = self.work.job(undoing)? else {
            return Ok(0);
        };
        let first = job.undo_of.map(|id| self.work.job(id)).transpose()?;
        let since = first.flatten().map_or(job.at, |first| first.at);
        let erased = self.erased_since(since)?;
        let steps = JobLog::steps(self.work.as_ref(), undoing)?.into_iter();
        let items = steps.flat_map(|step| step.content.items);
        let missed =
            items.filter(|item| item.outcome == ItemOutcome::Gone && !erased.contains(&item.key));
        Ok(u32::try_from(missed.count()).unwrap_or(u32::MAX))
    }
}
