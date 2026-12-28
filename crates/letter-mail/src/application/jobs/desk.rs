//! The part of the jobs that needs no server: the log and the store of this
//! computer, kept in step with each other.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::PortError;

use super::{
    local::{Local, changed_here},
    plan::Planner,
    undo::turned,
    work::Report,
};
use crate::{
    application::ports::jobs::JobLog,
    domain::{
        error::MailError,
        job::{Job, JobId, JobOrigin, MailChange, NewJob, Step, StepState},
        message::MessageId,
    },
    infrastructure::storage::MailStore,
};

/// Up to so many messages, a change of the user is a small act that goes
/// before large ones. Above that, the interface shows a plan.
const SMALL: usize = 50;
const UNDONE_WITHIN: TimeDelta = TimeDelta::days(30);
const REMEMBERED: TimeDelta = TimeDelta::days(365);

pub(super) struct Desk {
    pub log: Arc<dyn JobLog>,
    pub local: Local,
    /// Held while a job and the store change together. Otherwise an undo could
    /// see a step that has ended in the log and not yet here.
    turn: Mutex<()>,
}

impl Desk {
    pub fn new(store: Arc<MailStore>, log: Arc<dyn JobLog>) -> Self {
        Self {
            log,
            local: Local::new(store),
            turn: Mutex::default(),
        }
    }

    pub fn after_restart(&self, now: DateTime<Utc>) -> Result<(), MailError> {
        let _turn = self.turn();
        for step in self.log.interrupted()? {
            self.log
                .postpone(step.id, now, "the program ended meanwhile")?;
        }
        // The program may have ended between the log and the store, and
        // `mail.db` may be a new one.
        for job in self.log.unfinished()? {
            for step in self.log.steps(job.id)? {
                if step.state == StepState::Waiting {
                    self.local.hold(&step.content)?;
                    self.local.apply(&step.content)?;
                }
            }
        }
        self.log.clean_up(now - UNDONE_WITHIN, now - REMEMBERED)?;
        Ok(())
    }

    pub fn begin(
        &self,
        origin: JobOrigin,
        change: MailChange,
        ids: &[MessageId],
        reason: &str,
        hold_until: Option<DateTime<Utc>>,
    ) -> Result<JobId, MailError> {
        let _turn = self.turn();
        let plan = Planner::new(&self.local.store, &change).plan(ids)?;
        self.local.remember(plan.inboxes);
        self.start(&NewJob {
            origin,
            is_urgent: origin == JobOrigin::You && ids.len() <= SMALL,
            change,
            reason: reason.to_owned(),
            undo_of: None,
            hold_until,
            steps: plan.steps,
        })
    }

    pub fn undo(&self, id: JobId) -> Result<JobId, MailError> {
        let _turn = self.turn();
        let job = self.known(id)?;
        if let Some(done) = job.undone_by {
            return Ok(done);
        }
        if job.change == MailChange::Delete {
            return Err(MailError::NotUndoable);
        }
        if self.take_back(id)? {
            return Ok(id);
        }
        let steps = self.log.steps(id)?;
        if steps.is_empty() && job.tally.total > 0 {
            return Err(MailError::NotUndoable);
        }
        let steps = turned(&self.local.store, &steps)?;
        let count: usize = steps.iter().map(|step| step.items.len()).sum();
        self.start(&NewJob {
            origin: JobOrigin::You,
            change: job.change,
            reason: String::new(),
            undo_of: Some(id),
            is_urgent: count <= SMALL,
            hold_until: None,
            steps,
        })
    }

    pub fn cancel(&self, id: JobId) -> Result<bool, MailError> {
        let _turn = self.turn();
        self.known(id)?;
        self.take_back(id)
    }

    /// Notes what the server made of a step.
    pub fn settle(&self, step: &Step, report: &Report) -> Result<(), MailError> {
        let _turn = self.turn();
        self.local.settle(&step.content, report)?;
        self.log.finish(step.id, &report.result)?;
        self.local.release(&step.content)
    }

    fn start(&self, job: &NewJob) -> Result<JobId, MailError> {
        let id = self.log.add(Utc::now(), job)?;
        let changed = job.steps.iter().try_for_each(|step| {
            self.local.hold(step)?;
            self.local.apply(step)
        });
        if let Err(error) = changed {
            // What cannot be shown here must not happen behind the user's back.
            self.log.cancel(id)?;
            return Err(error);
        }
        Ok(id)
    }

    /// Cancels what did not go out, and restores it here.
    fn take_back(&self, id: JobId) -> Result<bool, MailError> {
        let before = self.log.steps(id)?;
        let is_all = self.log.cancel(id)?;
        let after = self.log.steps(id)?;
        // The last change of a message is taken back first.
        for (step, now) in before.iter().zip(&after).rev() {
            if now.state == StepState::Cancelled && step.state != StepState::Cancelled {
                self.local
                    .revert(&step.content, changed_here(&step.content))?;
                self.local.release(&step.content)?;
            }
        }
        Ok(is_all)
    }

    fn known(&self, id: JobId) -> Result<Job, MailError> {
        let missing = || PortError::NotFound(format!("job {}", id.0));
        Ok(self.log.job(id)?.ok_or_else(missing)?)
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
