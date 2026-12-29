//! What is still on its way to the servers.

use letter_accounts::AccountId;
use letter_core::MessageKey;
use letter_mail::{Job, JobId, JobLog, MailChange, MailError};

use super::{Dispatch, OPENED};

/// A job that has not ended, and the mailboxes where it has something to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningJob {
    pub job: Job,
    pub left: Vec<AccountId>,
}

impl Dispatch {
    /// The oldest first, without those that nobody asked for with a key.
    pub fn running(&self) -> Result<Vec<RunningJob>, MailError> {
        let jobs = self.work.unfinished()?.into_iter();
        jobs.filter(|job| job.reason != OPENED)
            .map(|job| {
                let left = self.work.accounts_left(job.id)?;
                Ok(RunningJob { job, left })
            })
            .collect()
    }

    /// The messages that these jobs moved, which stand somewhere else again
    /// when they are taken back.
    pub fn moved_by(&self, jobs: &[JobId]) -> Result<Vec<MessageKey>, MailError> {
        let mut moved = Vec::new();
        for id in jobs {
            let job = self.work.job(*id)?;
            let is_move = job.is_some_and(|job| {
                matches!(job.change, MailChange::Move(_) | MailChange::MoveTo(_))
            });
            if is_move {
                moved.extend(self.messages_of(*id)?);
            }
        }
        Ok(moved)
    }

    pub(super) fn messages_of(&self, job: JobId) -> Result<Vec<MessageKey>, MailError> {
        let steps = JobLog::steps(self.work.as_ref(), job)?.into_iter();
        let items = steps.flat_map(|step| step.content.items);
        Ok(items.map(|item| item.key).collect())
    }

    /// Takes back what of these deletions did not go out. False when a server
    /// has erased some of the mail already.
    pub fn call_off(&self, jobs: &[JobId]) -> Result<bool, MailError> {
        let mut is_all = true;
        for job in jobs {
            is_all &= self.jobs.cancel(*job)?;
        }
        Ok(is_all)
    }

    /// Stops a job, or lets it go on. Returns who has to be called for it.
    pub fn pause(&self, job: JobId, is_paused: bool) -> Result<Vec<AccountId>, MailError> {
        self.jobs.pause(job, is_paused)?;
        Ok(self.work.accounts_left(job)?)
    }
}
