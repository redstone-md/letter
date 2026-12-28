//! A step on its way.

use std::sync::Arc;

use chrono::{TimeDelta, Utc};
use tokio::runtime::Handle;

use super::{debts::Debt, desk::Desk};
use crate::domain::{
    error::MailError,
    job::{Step, StepId},
};

/// How long a step rests after each failure, in seconds; the last one repeats.
const RESTS: [i64; 5] = [2, 15, 60, 300, 1800];

/// A step that is with the server. It goes back to the log when the work ends
/// without a result, also when the task is dropped in the middle.
pub(super) struct Flight {
    desk: Arc<Desk>,
    step: StepId,
    attempts: u32,
    rest: TimeDelta,
    reason: String,
    has_landed: bool,
}

impl Flight {
    pub fn of(desk: &Arc<Desk>, step: &Step) -> Self {
        Self {
            desk: desk.clone(),
            step: step.id,
            attempts: step.attempts,
            rest: TimeDelta::zero(),
            reason: "the work was interrupted".into(),
            has_landed: false,
        }
    }

    /// Ends the flight. It blocks for a query when the step goes back.
    pub fn end(mut self, result: Result<(), &MailError>) {
        self.has_landed = true;
        if let Err(error) = result {
            let before = self.attempts.saturating_sub(1) as usize;
            self.rest = TimeDelta::seconds(RESTS[before.min(RESTS.len() - 1)]);
            self.reason = error.to_string();
            self.owe();
            self.desk.settle_debts();
        }
    }

    fn owe(&mut self) {
        self.desk.debts.add(Debt::PutBack {
            step: self.step,
            until: Utc::now() + self.rest,
            reason: std::mem::take(&mut self.reason),
        });
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        if self.has_landed {
            return;
        }
        // Noted at once, so that a run that begins now knows of it.
        self.owe();
        let desk = self.desk.clone();
        match Handle::try_current() {
            // The thread may carry the connections of other accounts.
            Ok(runtime) => drop(runtime.spawn_blocking(move || desk.settle_debts())),
            Err(_) => desk.settle_debts(),
        }
    }
}
