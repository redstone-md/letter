//! Undoable changes of any number of messages: writes jobs down, runs their
//! steps, undoes them.

mod alter;
mod bring;
mod debts;
mod desk;
mod effect;
mod flight;
mod groups;
mod local;
mod plan;
mod restart;
mod settling;
mod undo;
mod work;

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, Credential};

use self::{
    desk::{Desk, Taken},
    flight::Flight,
    work::Work,
};
use super::{off_thread::off_thread, ports::jobs::JobLog};
use crate::{
    domain::{
        error::MailError,
        job::{JobId, JobOrigin, MailChange, Step},
        message::MessageId,
    },
    infrastructure::{
        imap::{ImapConnection, Patience},
        storage::MailStore,
    },
};

/// Changes of mail on the servers that survive a lost connection and a
/// restart, and that can be taken back exactly.
///
/// `begin`, `undo` and `cancel` need no network: they write the job down and
/// change the store of this computer at once, so lists can be read again right
/// after them. They block for the time of the writing; `run` brings the
/// changes to the server. Use one value for the whole program, on the same
/// `MailStore` that synchronisation uses.
#[derive(Clone)]
pub struct Jobs {
    desk: Arc<Desk>,
    patience: Patience,
}

impl Jobs {
    /// How long a job that comes from a single letter key should be held, so
    /// that taking it back costs nothing.
    pub const KEY_HOLD: TimeDelta = TimeDelta::seconds(1);

    pub fn new(store: Arc<MailStore>, log: Arc<dyn JobLog>) -> Self {
        Self {
            desk: Arc::new(Desk::new(store, log)),
            patience: Patience::default(),
        }
    }

    /// Waits for silent servers as long as this instead of the usual time.
    pub fn with_patience(self, patience: Patience) -> Self {
        Self { patience, ..self }
    }

    /// Goes on with what the last run of the program left. Call it once at the
    /// start, before the first synchronisation.
    pub fn after_restart(&self) -> Result<(), MailError> {
        self.desk.after_restart(Utc::now())
    }

    /// Changes messages of any accounts. Ids that no longer exist are left out.
    ///
    /// At Gmail, copies of one message count once. A folder that the account
    /// lacks is made on the way.
    pub fn begin(
        &self,
        origin: JobOrigin,
        change: MailChange,
        ids: &[MessageId],
        reason: &str,
        hold_until: Option<DateTime<Utc>>,
    ) -> Result<JobId, MailError> {
        if change == MailChange::Delete && origin != JobOrigin::You {
            return Err(MailError::OnlyByUser);
        }
        self.desk.begin(origin, change, ids, reason, hold_until)
    }

    /// Restores every message that the job changed to its own earlier state,
    /// and no other. Returns the job that does so on the server; a second call
    /// returns the same one. It is the job itself, now cancelled, when nothing
    /// had gone out yet and no newer job builds on it. To take several back,
    /// begin with the newest.
    pub fn undo(&self, job: JobId) -> Result<JobId, MailError> {
        self.desk.undo(job)
    }

    /// Takes back what did not go out yet, and says whether that was
    /// everything. What did go out is for `undo`.
    pub fn cancel(&self, job: JobId) -> Result<bool, MailError> {
        self.desk.cancel(job)
    }

    /// Stops a job after the steps that are with a server, or lets it go on,
    /// now also when it rests after a failure. A restart does not change it.
    pub fn pause(&self, job: JobId, is_paused: bool) -> Result<(), MailError> {
        self.desk.pause(job, is_paused)
    }

    /// Brings the changes of one account to its server until nothing is due.
    /// Returns when to come again, `None` when nothing is left.
    ///
    /// After an error, come again as after a failed synchronisation: nothing is
    /// lost. A step that broke off is compared with the mailbox before it is
    /// repeated. The work may be dropped at any moment.
    pub async fn run(
        &self,
        account: &Account,
        credential: &Credential,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        self.run_watched(account, credential, &|_| {}).await
    }

    /// `run` that tells of every step the server answered, by its job. The
    /// numbers of the job are up to date then.
    pub async fn run_watched(
        &self,
        account: &Account,
        credential: &Credential,
        on_step: &(dyn Fn(JobId) + Send + Sync),
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        let mut line = None;
        let next = loop {
            let id = account.id.clone();
            let next = self
                .at_desk(move |desk| desk.next_at(&id, Utc::now()))
                .await?;
            if next.is_none_or(|next| next > Utc::now()) {
                break next;
            }
            let connection = match &mut line {
                Some(connection) => connection,
                none => none.insert(
                    ImapConnection::open_with(&account.imap, credential, self.patience).await?,
                ),
            };
            let id = account.id.clone();
            let desk = self.desk.clone();
            // The flight begins and ends on the worker, which goes on when the
            // work is dropped: no step may stay out with nobody to carry it.
            let taken = off_thread(move || {
                let taken = desk.take(&id, Utc::now())?;
                Ok::<_, MailError>(taken.map(|taken| {
                    let flight = Flight::of(&desk, &taken.step);
                    (taken, flight)
                }))
            });
            let Some((Taken { step, to_do }, flight)) = taken.await?? else {
                break Some(Utc::now() + Step::MEANWHILE);
            };
            match Work::carry_out(&self.desk, connection, &to_do).await {
                Ok(report) => {
                    let job = step.job;
                    let settled = self.at_desk(move |desk| {
                        let settled = desk.settle(&step, &report);
                        flight.end(settled.as_ref().copied());
                        settled
                    });
                    settled.await?;
                    on_step(job);
                }
                Err(error) => {
                    let error = off_thread(move || {
                        flight.end(Err(&error));
                        error
                    });
                    return Err(error.await?);
                }
            }
        };
        if let Some(connection) = line {
            connection.close().await;
        }
        Ok(next)
    }

    async fn at_desk<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Desk) -> Result<T, MailError> + Send + 'static,
    ) -> Result<T, MailError> {
        let desk = self.desk.clone();
        off_thread(move || work(&desk)).await?
    }
}
