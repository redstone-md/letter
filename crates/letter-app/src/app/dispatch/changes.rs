//! Marks and moves of the user, written down for the servers.

use std::{collections::HashSet, sync::Arc, time::Duration};

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::DecisionId;
use letter_mail::{
    Job, JobId, JobLog, JobOrigin, JobState, Jobs, MailChange, MailError, MailStore, MessageId,
};

use super::Dispatch;
use crate::app::triage::Move;

/// The reason of a job that nobody asked for with a key: a mail was opened, so
/// it is read. The journal leaves these out.
pub const OPENED: &str = "opened";

/// The reason of the moves that follow a decision begins with this. The numbers
/// of its lines in the journal come after it, so that both are taken back
/// together, also after a restart.
const DECIDED: &str = "decided ";

/// Whether a job only carries out a decision, which stands in the journal.
pub fn is_decided(reason: &str) -> bool {
    reason.starts_with(DECIDED)
}

/// The decisions that a job carries out.
fn decisions_of(reason: &str) -> Vec<DecisionId> {
    let numbers = reason.strip_prefix(DECIDED).unwrap_or_default();
    let numbers = numbers.split(' ').filter_map(|number| number.parse().ok());
    numbers.map(DecisionId).collect()
}

/// How long mail that is deleted for ever can still be brought back.
pub const DELETE_HOLD: Duration = Duration::from_secs(10);
/// Added for each mail: writing thousands of them down takes seconds, and the
/// time to take them back begins only then.
const DELETE_WRITING: Duration = Duration::from_millis(1);

/// As long as the journal offers it.
const TAKEN_BACK_WITHIN: TimeDelta = TimeDelta::days(30);
/// Far more than anybody does in that time.
pub(super) const JOBS: usize = 100_000;

/// Jobs that belong to one act of the user, and who has to carry them out.
#[derive(Debug, Clone, Default)]
pub struct Written {
    pub jobs: Vec<JobId>,
    pub accounts: HashSet<AccountId>,
    /// Deleted mail comes back, which only a synchronisation shows.
    pub brings_back: bool,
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
    pub fn follow(
        &self,
        store: &Arc<MailStore>,
        moves: &[Move],
        decisions: &[DecisionId],
    ) -> Result<Written, MailError> {
        let numbers: Vec<_> = decisions.iter().map(|id| id.0.to_string()).collect();
        let reason = format!("{DECIDED}{}", numbers.join(" "));
        let mut jobs = Vec::new();
        let targets: HashSet<_> = moves.iter().map(|step| step.to).collect();
        for role in targets {
            let steps = moves.iter().filter(|step| step.to == role);
            let standing = steps.map(|step| step.standing(store));
            let ids: Vec<_> = standing.collect::<Result<Vec<_>, _>>()?;
            let ids: Vec<_> = ids.into_iter().flatten().collect();
            if !ids.is_empty() {
                let written = self.change(MailChange::Move(role), &ids, &reason)?;
                jobs.extend(written.jobs);
            }
        }
        self.written(jobs)
    }

    /// These jobs, as far as they are remembered.
    pub fn known(&self, jobs: &[JobId]) -> Result<Vec<Job>, MailError> {
        let known = jobs.iter().map(|id| self.work.job(*id));
        let known = known.collect::<Result<Vec<_>, _>>()?;
        Ok(known.into_iter().flatten().collect())
    }

    /// The jobs that carried these decisions out and have nothing left to stand
    /// on, because every decision behind them is taken back. The oldest first.
    pub fn moves_of(&self, decisions: &[DecisionId]) -> Result<Vec<JobId>, MailError> {
        let since = Utc::now() - TAKEN_BACK_WITHIN;
        let mut found = Vec::new();
        for job in self.work.jobs(since, JOBS)?.into_iter().rev() {
            let behind = decisions_of(&job.reason);
            let is_open = job.undone_by.is_none() && job.state != JobState::Cancelled;
            if !is_open || !behind.iter().any(|id| decisions.contains(id)) {
                continue;
            }
            let mut are_undone = true;
            for id in behind {
                let line = self.work.decision_by_id(id)?;
                are_undone &= line.is_none_or(|line| line.undone_at.is_some());
            }
            if are_undone {
                found.push(job.id);
            }
        }
        Ok(found)
    }

    /// Takes jobs back, whatever the servers made of them already.
    pub fn undo(&self, jobs: &[JobId]) -> Result<Written, MailError> {
        let brings_back = self.spare(jobs)?;
        let undone = jobs.iter().rev().map(|job| self.jobs.undo(*job));
        let written = self.written(undone.collect::<Result<_, _>>()?)?;
        Ok(Written {
            brings_back,
            ..written
        })
    }

    /// Whoever takes mail back out of the trash does not want it erased by a
    /// deletion that still waits. Calls those off that touch these jobs.
    fn spare(&self, jobs: &[JobId]) -> Result<bool, MailError> {
        let waiting = self.work.unfinished()?.into_iter();
        let waiting: Vec<_> = waiting
            .filter(|job| job.change == MailChange::Delete)
            .collect();
        if waiting.is_empty() {
            return Ok(false);
        }
        let mut wanted = HashSet::new();
        for job in jobs {
            wanted.extend(self.messages_of(*job)?);
        }
        let mut has_spared = false;
        for deletion in waiting {
            let doomed = self.messages_of(deletion.id)?;
            if doomed.iter().any(|key| wanted.contains(key)) {
                self.jobs.cancel(deletion.id)?;
                has_spared = true;
            }
        }
        Ok(has_spared)
    }

    fn written(&self, jobs: Vec<JobId>) -> Result<Written, MailError> {
        let mut accounts = HashSet::new();
        for job in &jobs {
            accounts.extend(self.work.accounts_left(*job)?);
        }
        Ok(Written {
            jobs,
            accounts,
            brings_back: false,
        })
    }
}
