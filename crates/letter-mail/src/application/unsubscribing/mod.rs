//! Leaves newsletters for the user (RFC 8058, RFC 2369).

mod watching;
mod ways;

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, Credentials};
use letter_core::PortError;

use self::watching::Watch;
use super::{
    downloads::Downloads,
    off_thread::off_thread,
    ports::{
        outbox::OutboxLog,
        unsubscribing::{OneClick, UnsubscribeLog},
    },
};
use crate::{
    domain::{
        error::MailError,
        message::MessageId,
        unsubscribe::{
            NewUnsubscribe, Newsletter, Unsubscribe, UnsubscribeError, UnsubscribeId,
            UnsubscribeResult, offers::UnsubscribeOffers,
        },
    },
    infrastructure::{signatures::SignatureVerifier, storage::MailStore},
};

/// Seconds until a wish is tried again that found no network. The last one
/// repeats.
const RETRIES: [i64; 5] = [30, 60, 300, 900, 3600];
/// After that a wish without a network is given up.
const PATIENCE: TimeDelta = TimeDelta::days(1);

/// Carries out the wish to leave a newsletter, and looks whether it still
/// writes. Nothing here acts by itself: every request follows one `ask`, which
/// is one click of the user, and none is repeated once it may have arrived.
///
/// The program puts the newsletter to Quiet at the same moment; that is a
/// decision like any other and does not wait for the answer of a server.
///
/// `ask`, `take_back`, `confirm` and the lists need no network and block for
/// the time of a query. Use one value in one process.
pub struct Unsubscriber {
    store: Arc<MailStore>,
    log: Arc<dyn UnsubscribeLog>,
    outbox: Arc<dyn OutboxLog>,
    downloads: Downloads,
    verifier: SignatureVerifier,
    requests: Arc<dyn OneClick>,
    /// Held during a round, so that two do not fetch the same mail.
    round: tokio::sync::Mutex<Watch>,
}

impl Unsubscriber {
    /// `log` and `outbox` are the same `WorkStore` in the program.
    pub fn new(
        store: Arc<MailStore>,
        log: Arc<dyn UnsubscribeLog>,
        outbox: Arc<dyn OutboxLog>,
        verifier: SignatureVerifier,
        requests: Arc<dyn OneClick>,
    ) -> Self {
        Self {
            downloads: Downloads::new(store.clone()),
            store,
            log,
            outbox,
            verifier,
            requests,
            round: tokio::sync::Mutex::default(),
        }
    }

    /// The user wants no more of the newsletter that this mail belongs to. It
    /// goes on with the first `run` after `send_after`, the end of the undo
    /// time.
    ///
    /// `is_proven` is what the analysis found out about the sender of this mail
    /// (`SenderFacts::standing`). A newsletter that was asked before gives its
    /// former wish: there is no second request.
    pub fn ask(
        &self,
        message: MessageId,
        is_proven: bool,
        send_after: DateTime<Utc>,
    ) -> Result<Unsubscribe, UnsubscribeError> {
        if !is_proven {
            return Err(UnsubscribeError::Unproven);
        }
        let mail = self.store.message(message)?;
        let content = self.store.content(message)?;
        let newsletter = Newsletter::of(&mail.account, &content);
        let Some(newsletter) = newsletter
            .filter(|_| !mail.outgoing && !UnsubscribeOffers::of(&content.bulk).is_empty())
        else {
            return Err(UnsubscribeError::NoWay);
        };
        let wish = NewUnsubscribe {
            sender: mail.from.email.to_lowercase(),
            message: mail.key,
            marks: content.bulk,
            send_after,
            newsletter,
        };
        self.log.wish(Utc::now(), &wish)?;
        let standing = self.log.wish_about(&wish.newsletter)?;
        standing.ok_or_else(|| MailError::MessageNotFound(message.0).into())
    }

    /// Undo. False when it is too late: the request is on its way or out.
    pub fn take_back(&self, id: UnsubscribeId) -> Result<bool, MailError> {
        Ok(self.log.take_back(id)?)
    }

    /// The user says yes to a wish that `after_restart` asked about.
    pub fn confirm(&self, id: UnsubscribeId) -> Result<(), MailError> {
        Ok(self.log.confirm(id, Utc::now())?)
    }

    /// Call it once at the start, before the first `run`. Returns the wishes
    /// that Letter was closed over during their undo time.
    pub fn after_restart(&self) -> Result<Vec<Unsubscribe>, MailError> {
        Ok(self.log.restarted(Utc::now())?)
    }

    /// Every wish, the newest first, with what became of it.
    pub fn wishes(&self) -> Result<Vec<Unsubscribe>, MailError> {
        Ok(self.log.wishes()?)
    }

    pub fn wish_about(&self, newsletter: &Newsletter) -> Result<Option<Unsubscribe>, MailError> {
        Ok(self.log.wish_about(newsletter)?)
    }

    /// The user wants the newsletter again, so nothing is noted about it any
    /// more and it can be left once more.
    pub fn forget(&self, newsletter: &Newsletter) -> Result<(), MailError> {
        Ok(self.log.forget(newsletter)?)
    }

    /// Carries out what is due and returns when to come again. A letter to a
    /// list stands in the outbox afterwards, due at once: call for a round of
    /// the `PostRoom`.
    ///
    /// Dropping the future does not interrupt a request that is going out.
    pub async fn run(
        &self,
        accounts: &[Account],
        credentials: &Arc<Credentials>,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        let mut watch = self.round.lock().await;
        for wish in self.log(|log| log.due(Utc::now())).await? {
            let Some(account) = accounts
                .iter()
                .find(|account| account.id == wish.content.newsletter.account)
            else {
                let reason = "the account was removed".into();
                self.end(&wish, UnsubscribeResult::Refused { reason })
                    .await?;
                continue;
            };
            self.carry_out(&wish, account, credentials).await?;
        }
        let looked = watch.look(&self.store, &self.log, Utc::now()).await?;
        let next = self.log(|log| log.next_due()).await?;
        Ok(next.into_iter().chain(looked).min())
    }

    async fn end(&self, wish: &Unsubscribe, result: UnsubscribeResult) -> Result<(), MailError> {
        let id = wish.id;
        self.log(move |log| log.end(id, Utc::now(), &result)).await
    }

    /// Nothing went out, so a later attempt does no harm.
    async fn put_off(&self, wish: &Unsubscribe, reason: String) -> Result<(), MailError> {
        let (id, retry) = (wish.id, retry_at(wish, Utc::now()));
        self.log(move |log| note_no_network(log, id, retry, reason))
            .await
    }

    /// Uses the log on a blocking worker.
    async fn log<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn UnsubscribeLog) -> Result<T, PortError> + Send + 'static,
    ) -> Result<T, MailError> {
        let log = self.log.clone();
        Ok(off_thread(move || work(log.as_ref())).await??)
    }
}

/// `None` when the wish was tried often and for long enough. A computer that
/// was away for days still tries a few times.
fn retry_at(wish: &Unsubscribe, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let index = usize::try_from(wish.attempts).unwrap_or(usize::MAX);
    let pause = TimeDelta::seconds(RETRIES[index.min(RETRIES.len() - 1)]);
    let is_over = now - wish.added_at > PATIENCE && index >= RETRIES.len();
    (!is_over).then(|| now + pause)
}

fn note_no_network(
    log: &dyn UnsubscribeLog,
    id: UnsubscribeId,
    retry: Option<DateTime<Utc>>,
    reason: String,
) -> Result<(), PortError> {
    match retry {
        Some(retry) => log.put_off(id, retry, &UnsubscribeResult::NotNow { reason }),
        None => log.end(id, Utc::now(), &UnsubscribeResult::Refused { reason }),
    }
}
