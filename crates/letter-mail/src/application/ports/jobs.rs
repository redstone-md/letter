use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{MessageKey, PortError};

use crate::domain::job::{Departure, Job, JobId, NewJob, Step, StepId, StepResult};

/// The jobs and their steps, on `work.db`.
pub trait JobLog: Send + Sync {
    /// Writes a job with all its steps, in one transaction. Items may come with
    /// an outcome; a step without a waiting one is done at once. The others are
    /// `Prepared`, and nothing takes them before `start`.
    fn add(&self, at: DateTime<Utc>, job: &NewJob) -> Result<JobId, PortError>;

    /// Lets the prepared steps of a job go out.
    fn start(&self, job: JobId) -> Result<(), PortError>;

    /// The next step of an account that may go out now: urgent jobs first, then
    /// the oldest. It is `Sent` from here on, by one atomic change, so that two
    /// connections never take the same one. A step waits for older ones that
    /// have a message in common with it.
    fn take(&self, account: &AccountId, now: DateTime<Utc>) -> Result<Option<Step>, PortError>;

    /// Notes that a command of a step that was taken is about to change
    /// something. Only the first call for a step counts.
    fn depart(&self, step: StepId, departure: &Departure) -> Result<(), PortError>;

    /// Writes down what became of a step, and brings state and numbers of its
    /// job up to date, in one transaction.
    fn finish(&self, step: StepId, result: &StepResult) -> Result<(), PortError>;

    /// Puts a step back that was `Sent` and has no result. `Step::attempts`
    /// tells the next try that this one may have reached the server.
    fn postpone(&self, step: StepId, until: DateTime<Utc>, error: &str) -> Result<(), PortError>;

    /// Steps that were `Sent` when the program ended. Asked once at the start,
    /// before the first `take`.
    fn interrupted(&self) -> Result<Vec<Step>, PortError>;

    /// The steps that `cancel` drops now, the oldest first: those that never
    /// went out, prepared ones included. One that was tried and put back may
    /// have gone out. One that a newer job relies on, because it changes the
    /// same message further, has to go its way.
    fn cancellable(&self, job: JobId) -> Result<Vec<StepId>, PortError>;

    /// Cancels these steps and says whether that was everything.
    fn cancel(&self, job: JobId) -> Result<bool, PortError>;

    /// Keeps the steps of a job from going out, or lets them go again; those
    /// that rest after a failure are then due at once. A step that is with the
    /// server ends there. A newer job that needs a message of a paused one
    /// still takes the step about it along, because the last change of the user
    /// has to be the last one on the server.
    fn pause(&self, job: JobId, is_paused: bool) -> Result<(), PortError>;

    fn job(&self, id: JobId) -> Result<Option<Job>, PortError>;

    /// The steps with their items, for undo; empty 30 days after the job.
    fn steps(&self, job: JobId) -> Result<Vec<Step>, PortError>;

    /// The steps of a job that have one of these messages, with no other items.
    fn steps_about(&self, job: JobId, messages: &[MessageKey]) -> Result<Vec<Step>, PortError>;

    /// The newest jobs that began at this moment or later.
    fn jobs(&self, since: DateTime<Utc>, limit: usize) -> Result<Vec<Job>, PortError>;

    /// Jobs that still have something to do, the oldest first.
    fn unfinished(&self) -> Result<Vec<Job>, PortError>;

    /// When `take` will have a step of this account, at the earliest: `now` when
    /// it has one already, `None` when none is waiting. A step that waits for
    /// an older one is not due before that one. When another connection has the
    /// older one, the answer is `Step::MEANWHILE` from now.
    fn next_at(
        &self,
        account: &AccountId,
        now: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, PortError>;

    /// Drops the steps of finished jobs from before the first moment, which
    /// ends their undo, and the jobs from before the second.
    fn clean_up(&self, steps: DateTime<Utc>, jobs: DateTime<Utc>) -> Result<(), PortError>;
}
