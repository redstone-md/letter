//! Everything the user does to mail on servers: marks, moves, drafts, letters.
//! It is written down here first and brought to the servers afterwards.

mod changes;
mod come_back;
mod couriers;
mod early_drafts;
mod events;
mod follow_up;
mod leaving;
mod letter_carrier;
mod letters;
mod line;
mod local_carrier;
mod meetings;
mod newsletters;
mod post_box;
mod rounds;
mod running;
#[cfg(test)]
mod tests;

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError},
};

use letter_mail::{
    DnsServers, Drafts, HttpsOneClick, Job, JobId, JobLog, Jobs, MailError, MailStore, PostRoom,
    SignatureVerifier, Unsubscriber,
};
use letter_work::WorkStore;

pub use changes::{DELETE_HOLD, OPENED, Written, is_decided};
pub use come_back::Returned;
pub use couriers::{Couriers, Roads};
pub use events::{DispatchEvent, Halt, Refusal, SentLetter};
pub use follow_up::{FollowUp, PATIENCE, Seen, Waiting};
pub use leaving::Leaves;
pub use letters::is_unclear;
pub use line::{ActLost, Line};
pub use running::RunningJob;

/// One of each for the whole program: they keep in memory what a full disk did
/// not take, and which drafts are open. Only the program that holds the data
/// folder may have it.
pub struct Dispatch {
    pub jobs: Jobs,
    pub drafts: Drafts,
    pub post: PostRoom,
    pub unsubscriber: Unsubscriber,
    /// Acts of the user, one after another.
    pub line: Line,
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    /// Jobs whose refusals are on their way to the user.
    told: Mutex<HashSet<JobId>>,
}

impl Dispatch {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> std::io::Result<Self> {
        let one_click = HttpsOneClick::new().map_err(std::io::Error::other)?;
        Ok(Self {
            jobs: Jobs::new(store.clone(), work.clone()),
            drafts: Drafts::new(store.clone(), work.clone()),
            post: PostRoom::new(store.clone(), work.clone()),
            unsubscriber: Unsubscriber::new(
                store.clone(),
                work.clone(),
                work.clone(),
                SignatureVerifier::new(DnsServers::System),
                Arc::new(one_click),
            ),
            line: Line::new()?,
            store,
            work,
            told: Mutex::default(),
        })
    }

    /// Goes on with what the last run left. Once, before anything goes out and
    /// before the first synchronisation.
    pub fn resume(&self) -> Result<(), MailError> {
        let jobs = self.jobs.after_restart();
        // Letters must not depend on what became of the jobs.
        self.post.after_restart()?;
        self.unsubscriber.after_restart()?;
        jobs
    }

    /// What servers refused and nobody was told of, also when it was asked for
    /// before the last start. `told_of` ends it.
    fn refusals(&self) -> Result<Vec<Refusal>, MailError> {
        let mut refusals = Vec::new();
        for job in self.work.untold_refusals()? {
            if !self.is_news(&job) {
                continue;
            }
            let is_undo = job.undo_of.is_some();
            let missed = if is_undo { self.missed(job.id)? } else { 0 };
            let count = job.tally.refused + job.tally.ambiguous;
            if count + missed == 0 {
                self.told_of(&[job.id])?;
                continue;
            }
            let steps = JobLog::steps(self.work.as_ref(), job.id)?;
            refusals.push(Refusal {
                job: job.id,
                change: job.change,
                is_undo,
                count,
                missed,
                total: job.tally.total,
                reason: steps.into_iter().find_map(|step| step.error),
            });
        }
        Ok(refusals)
    }

    /// The user has read of these refusals.
    pub fn told_of(&self, jobs: &[JobId]) -> Result<(), MailError> {
        Ok(self.work.told_of(jobs)?)
    }

    /// Several workers look for them, and each is told once.
    fn is_news(&self, job: &Job) -> bool {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.insert(job.id)
    }
}
