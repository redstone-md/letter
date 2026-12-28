//! Everything the user does to mail on servers: marks, moves, drafts, letters.
//! It is written down here first and brought to the servers afterwards.

mod changes;
mod couriers;
mod early_drafts;
mod events;
mod letter_carrier;
mod line;
mod local_carrier;
mod post_box;
mod rounds;
mod running;
#[cfg(test)]
mod tests;

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError},
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::MessageKey;
use letter_mail::{
    DraftId, DraftStore, Drafts, Job, JobId, JobLog, JobState, Jobs, MailError, MailStore,
    MimeParser, OutboxLog, Outgoing, OutgoingId, PostRoom, ReadStage,
};
use letter_work::WorkStore;

pub use changes::{DELETE_HOLD, OPENED, Written, is_decided};
pub use couriers::{Couriers, Roads};
pub use events::{DispatchEvent, Halt, Refusal, SentLetter};
pub use line::Line;
pub use running::RunningJob;

/// Sent mail whose draft is still here is looked for so far back. A computer
/// may stay off for weeks right after a letter went out.
const SENT_LATELY: TimeDelta = TimeDelta::days(60);
/// Jobs that are looked through for refusals.
const LATEST_JOBS: usize = 200;

/// One of each for the whole program: they keep in memory what a full disk did
/// not take, and which drafts are open. Only the program that holds the data
/// folder may have it.
pub struct Dispatch {
    pub jobs: Jobs,
    pub drafts: Drafts,
    pub post: PostRoom,
    /// Acts of the user, one after another.
    pub line: Line,
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    started_at: DateTime<Utc>,
    /// Jobs whose refusals the user knows.
    told: Mutex<HashSet<JobId>>,
}

impl Dispatch {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> std::io::Result<Self> {
        Ok(Self {
            jobs: Jobs::new(store.clone(), work.clone()),
            drafts: Drafts::new(store.clone(), work.clone()),
            post: PostRoom::new(store.clone(), work.clone()),
            line: Line::new()?,
            store,
            work,
            started_at: Utc::now(),
            told: Mutex::default(),
        })
    }

    /// Goes on with what the last run left. Once, before anything goes out and
    /// before the first synchronisation.
    pub fn resume(&self) -> Result<(), MailError> {
        let jobs = self.jobs.after_restart();
        // Letters must not depend on what became of the jobs.
        self.post.after_restart()?;
        self.settle_sent()?;
        jobs
    }

    /// Letters that are not out, the oldest first.
    pub fn unsent(&self) -> Result<Vec<Outgoing>, MailError> {
        Ok(self.work.unsent()?)
    }

    /// The letter of a draft that waits in the outbox.
    pub fn letter_of(&self, draft: DraftId) -> Result<Option<Outgoing>, MailError> {
        let mut unsent = self.unsent()?.into_iter();
        Ok(unsent.find(|letter| letter.content.draft == Some(draft)))
    }

    /// Stops the letter of a draft that is opened again or thrown away. Returns
    /// the letters that are left.
    pub fn hold_back(&self, draft: DraftId) -> Result<Vec<Outgoing>, MailError> {
        if let Some(letter) = self.letter_of(draft)?
            && self.post.recall(letter.id)?.is_none()
        {
            return Err(MailError::AlreadyPosted(letter.id));
        }
        self.unsent()
    }

    /// Drops the drafts of letters that are out. The draft is the mark that this
    /// was not done yet, so it goes last and a crash repeats the rest. Returns
    /// the letters: what they shall bring about is up to the caller. After a
    /// crash right here that is lost, and their cases stay in sight.
    pub fn settle_sent(&self) -> Result<Vec<SentLetter>, MailError> {
        let open: HashSet<DraftId> = self.work.drafts()?.iter().map(|it| it.id).collect();
        if open.is_empty() {
            return Ok(Vec::new());
        }
        let now = Utc::now();
        let mut sent = Vec::new();
        for letter in self.work.sent_since(now - SENT_LATELY)? {
            if let Some(draft) = letter.content.draft.filter(|draft| open.contains(draft)) {
                self.drafts.discard(draft, now)?;
                sent.push(SentLetter {
                    key: self.copy_of(&letter)?,
                    account: letter.content.account,
                    follow_up: letter.content.follow_up,
                });
            }
        }
        Ok(sent)
    }

    /// The copy of a sent letter among the mail here.
    fn copy_of(&self, letter: &Outgoing) -> Result<Option<MessageKey>, MailError> {
        let content = &letter.content;
        let copy = self.store.sent_as(&content.account, &content.mail.rfc_id)?;
        Ok(copy.map(|copy| copy.key))
    }

    /// What a letter says that waits in the outbox. The lists come without it.
    pub fn text_of(&self, id: OutgoingId) -> Result<Option<String>, MailError> {
        let letter = self.work.outgoing(id)?;
        let raw = letter.map(|letter| letter.content.mail.raw);
        let mail = raw.and_then(|raw| MimeParser.parse(&raw, None, ReadStage::Complete));
        Ok(mail.map(|mail| mail.body))
    }

    /// What servers refused since the start and nobody was told yet.
    fn refusals(&self) -> Result<Vec<Refusal>, MailError> {
        let mut refusals = Vec::new();
        for job in self.work.jobs(self.started_at, LATEST_JOBS)? {
            let count = job.tally.refused + job.tally.ambiguous;
            if job.state != JobState::Done || count == 0 || !self.is_news(&job) {
                continue;
            }
            let steps = JobLog::steps(self.work.as_ref(), job.id)?;
            refusals.push(Refusal {
                change: job.change,
                is_undo: job.undo_of.is_some(),
                count,
                total: job.tally.total,
                reason: steps.into_iter().find_map(|step| step.error),
            });
        }
        Ok(refusals)
    }

    fn is_news(&self, job: &Job) -> bool {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.insert(job.id)
    }
}
