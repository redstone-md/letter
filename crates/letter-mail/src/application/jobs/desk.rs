//! The part of the jobs that needs no server: the log and the store of this
//! computer, kept in step with each other.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::PortError;

use super::{
    debts::{Debt, Debts},
    local::{Local, changed_here},
    plan::Planner,
    undo::{informed, turned},
    work::Report,
};
use crate::{
    application::ports::jobs::JobLog,
    domain::{
        error::MailError,
        job::{Job, JobId, JobOrigin, JobState, MailChange, NewJob, Step, StepState},
        message::MessageId,
    },
    infrastructure::storage::MailStore,
};

/// Up to so many messages, a change of the user is a small act that goes
/// before large ones. Above that, the interface shows a plan.
const SMALL: usize = 50;
/// Until something is tried again that could not be written down.
const DEBTS_WAIT: TimeDelta = TimeDelta::seconds(15);

pub(super) struct Desk {
    pub log: Arc<dyn JobLog>,
    pub local: Local,
    pub debts: Debts,
    /// Held while a job and the store change together. Otherwise an undo could
    /// see a step that has ended in the log and not yet here.
    turn: Mutex<()>,
    /// Undos that began before their job had ended, with that job. What the
    /// server made of it is known only when the undo goes out.
    early: Mutex<HashMap<JobId, JobId>>,
}

/// A step that goes out now.
pub(super) struct Taken {
    /// As it was written down, which is what changed here.
    pub step: Step,
    /// The same with what became known since then.
    pub to_do: Step,
}

impl Desk {
    pub fn new(store: Arc<MailStore>, log: Arc<dyn JobLog>) -> Self {
        Self {
            log,
            local: Local::new(store),
            debts: Debts::default(),
            turn: Mutex::default(),
            early: Mutex::default(),
        }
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
        // What is left of it has to end, or the way back waits for it.
        self.log.pause(id, false)?;
        let steps = self.log.steps(id)?;
        if steps.is_empty() && job.tally.total > 0 {
            return Err(MailError::NotUndoable);
        }
        let is_early = steps
            .iter()
            .any(|step| matches!(step.state, StepState::Waiting | StepState::Sent));
        let steps = turned(&self.local.store, &steps)?;
        let count: usize = steps.iter().map(|step| step.items.len()).sum();
        let undo = self.start(&NewJob {
            origin: JobOrigin::You,
            change: job.change,
            reason: String::new(),
            undo_of: Some(id),
            is_urgent: count <= SMALL,
            hold_until: None,
            steps,
        })?;
        if is_early {
            self.early().insert(undo, id);
        }
        Ok(undo)
    }

    pub fn cancel(&self, id: JobId) -> Result<bool, MailError> {
        let _turn = self.turn();
        self.known(id)?;
        self.take_back(id)
    }

    pub fn pause(&self, id: JobId, is_paused: bool) -> Result<(), MailError> {
        let _turn = self.turn();
        self.known(id)?;
        Ok(self.log.pause(id, is_paused)?)
    }

    /// When `run` has to look again.
    pub fn next_at(
        &self,
        account: &AccountId,
        now: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        self.settle_debts();
        let owed = self.debts.has_any().then(|| now + DEBTS_WAIT);
        let next = self.log.next_at(account, now)?;
        Ok(next.into_iter().chain(owed).min())
    }

    pub fn settle_debts(&self) {
        drop(self.turn());
    }

    /// The next step for the server.
    pub fn take(
        &self,
        account: &AccountId,
        now: DateTime<Utc>,
    ) -> Result<Option<Taken>, MailError> {
        let _turn = self.turn();
        let Some(step) = self.log.take(account, now)? else {
            return Ok(None);
        };
        let origin = self.early().get(&step.job).copied();
        let about = origin.map(|origin| {
            let items = step.content.items.iter();
            let keys: Vec<_> = items.map(|item| item.key.clone()).collect();
            self.log.steps_about(origin, &keys)
        });
        let to_do = match about {
            Some(Ok(steps)) => informed(&step, &steps),
            Some(Err(error)) => {
                self.log.postpone(step.id, now, &error.to_string())?;
                return Err(error.into());
            }
            None => step.clone(),
        };
        Ok(Some(Taken { step, to_do }))
    }

    /// Notes what the server made of a step.
    pub fn settle(&self, step: &Step, report: &Report) -> Result<(), MailError> {
        let _turn = self.turn();
        self.local.settle(&step.content, report)?;
        self.log.finish(step.id, &report.result)?;
        self.local.let_go(&step.content, report)?;
        if self.early().contains_key(&step.job) && self.known(step.job)?.state == JobState::Done {
            self.early().remove(&step.job);
        }
        Ok(())
    }

    fn start(&self, job: &NewJob) -> Result<JobId, MailError> {
        let id = self.log.add(Utc::now(), job)?;
        let mut changed = 0;
        let begun = (|| {
            for step in &job.steps {
                self.local.hold(step)?;
            }
            for step in &job.steps {
                self.local.apply(step)?;
                changed += 1;
            }
            Ok(self.log.start(id)?)
        })();
        if let Err(error) = begun {
            // What cannot be shown here must not happen behind the user's
            // back. The steps are only prepared, so nothing takes them, also
            // when the disk is too full to cancel them.
            self.debts.add(Debt::Abandon {
                job: id,
                steps: job.steps.clone(),
                changed,
            });
            self.pay_debts();
            return Err(error);
        }
        Ok(id)
    }

    /// Restores what did not go out, and cancels it. In this order, a program
    /// that ends in the middle makes the change once more at the next start,
    /// and neither half of it is lost.
    fn take_back(&self, id: JobId) -> Result<bool, MailError> {
        let dropped = self.log.cancellable(id)?;
        let mut steps = self.log.steps(id)?;
        steps.retain(|step| dropped.contains(&step.id));
        // The last change of a message is taken back first.
        let mut newest_first = steps.iter().rev();
        let cancelled = newest_first
            .try_for_each(|step| {
                let changed = changed_here(&step.content);
                self.local.revert(&step.content, changed)
            })
            .and_then(|()| Ok(self.log.cancel(id)?));
        match cancelled {
            Ok(is_all) => {
                for step in &steps {
                    self.local.give_way(&step.content)?;
                }
                Ok(is_all)
            }
            Err(error) => {
                for step in &steps {
                    self.local.apply(&step.content)?;
                }
                Err(error)
            }
        }
    }

    fn known(&self, id: JobId) -> Result<Job, MailError> {
        let missing = || PortError::NotFound(format!("job {}", id.0));
        Ok(self.log.job(id)?.ok_or_else(missing)?)
    }

    /// What could not be written down before comes first: the next change may
    /// be about the same messages.
    pub(super) fn turn(&self) -> MutexGuard<'_, ()> {
        let turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.pay_debts();
        turn
    }

    pub(super) fn early(&self) -> MutexGuard<'_, HashMap<JobId, JobId>> {
        self.early.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
