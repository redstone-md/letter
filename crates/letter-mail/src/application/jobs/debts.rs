//! What could not be written down when it happened, because the disk was full
//! for instance. It is kept in memory and tried again before anything else.

use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Utc};

use super::{desk::Desk, local::changed_here};
use crate::domain::{
    error::MailError,
    job::{JobId, NewStep, StepId},
};

#[derive(Debug)]
pub(super) enum Debt {
    /// A step that is not with the server any more, and that has no result.
    PutBack {
        step: StepId,
        until: DateTime<Utc>,
        reason: String,
    },
    /// A job that could not begin.
    Abandon {
        job: JobId,
        steps: Vec<NewStep>,
        /// So many of the steps are still changed here.
        changed: usize,
    },
}

#[derive(Debug, Default)]
pub(super) struct Debts(Mutex<Vec<Debt>>);

impl Debts {
    pub fn add(&self, debt: Debt) {
        self.list().push(debt);
    }

    pub fn has_any(&self) -> bool {
        !self.list().is_empty()
    }

    fn list(&self) -> MutexGuard<'_, Vec<Debt>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Desk {
    /// Tries once more what failed. Whoever calls it has the turn.
    pub(super) fn pay_debts(&self) {
        let debts = std::mem::take(&mut *self.debts.list());
        for mut debt in debts {
            if let Err(error) = self.pay(&mut debt) {
                tracing::warn!(%error, "a job could not be put in order yet");
                self.debts.add(debt);
            }
        }
    }

    /// What is done already is taken out of the debt.
    fn pay(&self, debt: &mut Debt) -> Result<(), MailError> {
        match debt {
            Debt::PutBack {
                step,
                until,
                reason,
            } => Ok(self.log.postpone(*step, *until, reason)?),
            Debt::Abandon {
                job,
                steps,
                changed,
            } => {
                while *changed > 0 {
                    let step = &steps[*changed - 1];
                    self.local.revert(step, changed_here(step))?;
                    *changed -= 1;
                }
                for step in steps.drain(..) {
                    if let Err(error) = self.local.give_way(&step) {
                        tracing::warn!(%error, "flags from elsewhere were not stored");
                    }
                }
                self.log.cancel(*job)?;
                Ok(())
            }
        }
    }
}
