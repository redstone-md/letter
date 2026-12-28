//! What the last run of the program left.

use chrono::{DateTime, TimeDelta, Utc};

use super::{desk::Desk, local::changed_here};
use crate::domain::{
    error::MailError,
    job::{Job, StepState},
};

const UNDONE_WITHIN: TimeDelta = TimeDelta::days(30);
const REMEMBERED: TimeDelta = TimeDelta::days(365);

impl Desk {
    pub fn after_restart(&self, now: DateTime<Utc>) -> Result<(), MailError> {
        let _turn = self.turn();
        for step in self.log.interrupted()? {
            self.log
                .postpone(step.id, now, "the program ended meanwhile")?;
        }
        // The program may have ended between the log and the store, and
        // `mail.db` may be a new one.
        let unfinished = self.log.unfinished()?;
        self.drop_prepared(&unfinished)?;
        for job in unfinished {
            if let Some(origin) = job.undo_of {
                self.early().insert(job.id, origin);
            }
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

    /// Prepared steps belong to a job whose beginning did not end, or to an
    /// old copy of the log. Neither may go out behind the user's back.
    fn drop_prepared(&self, unfinished: &[Job]) -> Result<(), MailError> {
        for job in unfinished.iter().rev() {
            let mut steps = self.log.steps(job.id)?;
            steps.retain(|step| step.state == StepState::Prepared);
            for step in steps.iter().rev() {
                self.local
                    .revert(&step.content, changed_here(&step.content))?;
                self.local.doubt(&step.content)?;
            }
            if !steps.is_empty() {
                self.log.cancel(job.id)?;
            }
        }
        Ok(())
    }
}
