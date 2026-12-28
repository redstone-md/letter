//! Marks and moves of the user, written down for the servers.

use std::{collections::HashSet, sync::Arc, time::Duration};

use chrono::Utc;
use letter_accounts::AccountId;
use letter_mail::{JobId, JobLog, JobOrigin, Jobs, MailChange, MailError, MailStore, MessageId};

use super::Dispatch;
use crate::app::triage::Move;

/// The reason of a job that nobody asked for with a key: a mail was opened, so
/// it is read. The journal leaves these out.
pub const OPENED: &str = "opened";

/// How long mail that is deleted for ever can still be brought back.
pub const DELETE_HOLD: Duration = Duration::from_secs(10);
/// Added for each mail: writing thousands of them down takes seconds, and the
/// time to take them back begins only then.
const DELETE_WRITING: Duration = Duration::from_millis(1);

/// Jobs that belong to one act of the user, and who has to carry them out.
#[derive(Debug, Clone, Default)]
pub struct Written {
    pub jobs: Vec<JobId>,
    pub accounts: HashSet<AccountId>,
}

impl Dispatch {
    /// Changes these messages here, and on their servers a moment later.
    pub fn change(
        &self,
        change: MailChange,
        ids: &[MessageId],
        reason: &str,
    ) -> Result<Written, MailError> {
        let count = u32::try_from(ids.len()).unwrap_or(u32::MAX);
        let hold = match change {
            _ if reason == OPENED => None,
            MailChange::Delete => Some(Utc::now() + DELETE_HOLD + DELETE_WRITING * count),
            _ => Some(Utc::now() + Jobs::KEY_HOLD),
        };
        let job = self.jobs.begin(JobOrigin::You, change, ids, reason, hold)?;
        self.written(vec![job])
    }

    /// The moves that follow a decision, one job for each folder.
    pub fn follow(&self, store: &Arc<MailStore>, moves: &[Move]) -> Result<Written, MailError> {
        let mut jobs = Vec::new();
        let targets: HashSet<_> = moves.iter().map(|step| step.to).collect();
        for role in targets {
            let steps = moves.iter().filter(|step| step.to == role);
            let standing = steps.map(|step| step.standing(store));
            let ids: Vec<_> = standing.collect::<Result<Vec<_>, _>>()?;
            let ids: Vec<_> = ids.into_iter().flatten().collect();
            if !ids.is_empty() {
                let written = self.change(MailChange::Move(role), &ids, "")?;
                jobs.extend(written.jobs);
            }
        }
        self.written(jobs)
    }

    /// Takes jobs back, whatever the servers made of them already.
    pub fn undo(&self, jobs: &[JobId]) -> Result<Written, MailError> {
        let undone = jobs.iter().rev().map(|job| self.jobs.undo(*job));
        self.written(undone.collect::<Result<_, _>>()?)
    }

    fn written(&self, jobs: Vec<JobId>) -> Result<Written, MailError> {
        let mut accounts = HashSet::new();
        for job in &jobs {
            let steps = JobLog::steps(self.work.as_ref(), *job)?;
            accounts.extend(steps.into_iter().map(|step| step.content.account));
        }
        Ok(Written { jobs, accounts })
    }
}
