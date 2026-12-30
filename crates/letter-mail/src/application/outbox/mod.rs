//! Mail on its way out: holds it for the undo time, sends each message once,
//! files the copy.

mod clerk;
mod copies;
mod endings;
mod pauses;
mod settling;

use std::sync::Arc;

use chrono::{DateTime, Utc};
use futures::future::join_all;
use letter_accounts::{Account, Credentials};
use letter_core::PortError;

pub(crate) use copies::keep_sent;

use self::{clerk::Clerk, copies::SentFolder, endings::Endings, pauses::Pauses};
use super::{off_thread::off_thread, ports::outbox::OutboxLog};
use crate::{
    domain::{
        draft::Draft,
        error::MailError,
        outgoing::{NewOutgoing, Outgoing, OutgoingId, OutgoingMail, OutgoingState, SendResult},
        send_plan::SendPlan,
        stored_draft::DraftId,
    },
    infrastructure::{
        composing::{MimeComposer, redated, says_the_same},
        smtp::SmtpSender,
        storage::MailStore,
    },
};

/// So many messages go out at the same time. A large one must not hold up the
/// others.
const AT_ONCE: usize = 3;

/// Everything about a message that is not in its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posting {
    /// The stored draft, which stays until the message is out. It has to be in
    /// the `DraftStore` already. A second `post` of the same draft does not make
    /// a second message.
    pub draft: Option<DraftId>,
    /// The end of the undo time, or the moment the user chose.
    pub send_after: DateTime<Utc>,
    /// See `NewOutgoing::follow_up`.
    pub follow_up: Option<String>,
    /// See `NewOutgoing::answers_case`.
    pub answers_case: Option<i64>,
    /// See `NewOutgoing::replaces_unclear`.
    pub replaces_unclear: bool,
}

/// Sends mail from the outbox on the disk.
///
/// `post`, `recall`, `release` and `after_restart` need no network and block
/// for the time of a query. `run` does the rest.
pub struct PostRoom {
    log: Arc<dyn OutboxLog>,
    sender: SmtpSender,
    sent: SentFolder,
    pauses: Pauses,
    endings: Arc<Endings>,
    /// Held while copies are looked for and filed. Two at once would both miss
    /// a copy and both upload it.
    desk: tokio::sync::Mutex<()>,
}

impl PostRoom {
    pub fn new(store: Arc<MailStore>, log: Arc<dyn OutboxLog>) -> Self {
        Self {
            log,
            sender: SmtpSender::default(),
            sent: SentFolder::new(store),
            pauses: Pauses::default(),
            endings: Arc::default(),
            desk: tokio::sync::Mutex::default(),
        }
    }

    /// Encodes a message and writes it down. It goes out with the first `run`
    /// after `send_after`.
    ///
    /// `AlreadyPosted` when this draft is being sent, was sent or is unclear:
    /// the text given here does not go out, and the user has to know.
    pub fn post(
        &self,
        account: &Account,
        draft: &Draft,
        posting: Posting,
    ) -> Result<OutgoingId, MailError> {
        self.post_mail(account, MimeComposer.prepare(account, draft)?, posting)
    }

    /// `post` for a mail that is encoded already, such as the answer to an
    /// invitation. Without a draft in `posting` every call sends a message.
    pub fn post_mail(
        &self,
        account: &Account,
        mail: OutgoingMail,
        posting: Posting,
    ) -> Result<OutgoingId, MailError> {
        self.hand_in(account, mail, posting, None)
    }

    /// `post` for a message that goes out at a chosen moment, "Send later".
    /// The plan takes the place of `Posting::send_after`, and the message bears
    /// its date.
    ///
    /// It survives a restart, sleep and another time zone, and can be recalled
    /// until it goes out. If the program or the network comes back up to
    /// `NewOutgoing::LATEST` after the moment, the message goes out by itself;
    /// after that it is `Asking`.
    pub fn post_later(
        &self,
        account: &Account,
        draft: &Draft,
        posting: Posting,
        plan: SendPlan,
    ) -> Result<OutgoingId, MailError> {
        let mut mail = MimeComposer.prepare(account, draft)?;
        mail.raw = redated(&mail.raw, plan.at);
        self.hand_in(account, mail, posting, Some(plan))
    }

    fn hand_in(
        &self,
        account: &Account,
        mail: OutgoingMail,
        posting: Posting,
        plan: Option<SendPlan>,
    ) -> Result<OutgoingId, MailError> {
        let entry = NewOutgoing {
            account: account.id.clone(),
            mail,
            draft: posting.draft,
            send_after: plan.map_or(posting.send_after, |plan| plan.at),
            plan,
            follow_up: posting.follow_up,
            answers_case: posting.answers_case,
            replaces_unclear: posting.replaces_unclear,
        };
        if entry.replaces_unclear {
            // How the message before ended may be known and not written down yet.
            self.endings.write(self.log.as_ref(), None)?;
        }
        let id = self.log.add(Utc::now(), &entry)?;
        if entry.draft.is_some() {
            let kept = self.log.outgoing(id)?;
            if kept.is_some_and(|kept| kept.content.mail.rfc_id != entry.mail.rfc_id) {
                return Err(MailError::AlreadyPosted(id));
            }
        }
        Ok(id)
    }

    /// Whether this draft says the same to the same people as a message that is
    /// here already, so that the message can go out in its place.
    pub fn is_unchanged(
        &self,
        id: OutgoingId,
        account: &Account,
        draft: &Draft,
    ) -> Result<bool, MailError> {
        let kept = self.log.outgoing(id)?.map(|kept| kept.content);
        let Some(kept) = kept.filter(|kept| kept.account == account.id) else {
            return Ok(false);
        };
        Ok(says_the_same(
            &kept.mail,
            &MimeComposer.prepare(account, draft)?,
        ))
    }

    /// Takes a message back: undo, editing, giving up. `None` when it is too
    /// late, because it is being sent or was sent.
    pub fn recall(&self, id: OutgoingId) -> Result<Option<Outgoing>, MailError> {
        self.endings.write(self.log.as_ref(), None)?;
        Ok(self.log.recall(id)?)
    }

    /// The user wants the message to go out from this moment on: "Send now",
    /// "Try again", and "Send again, it may arrive twice". It keeps its
    /// Message-ID. A plan for later is dropped. What is being sent or was sent
    /// stays as it is.
    pub fn release(&self, id: OutgoingId, send_after: DateTime<Utc>) -> Result<(), MailError> {
        self.reschedule(id, send_after, None, true).map(drop)
    }

    /// Gives a message that has not gone out another moment, also one that was
    /// too late and waits for a word of the user.
    ///
    /// `TooLate` when it is being sent or was sent, `MayHaveArrived` when nobody
    /// knows: ask the user first, then call `plan_again`.
    pub fn plan(&self, id: OutgoingId, plan: SendPlan) -> Result<(), MailError> {
        self.move_to(id, plan, false)
    }

    /// `plan` for a message that may have arrived, once the user said that it
    /// may arrive twice.
    pub fn plan_again(&self, id: OutgoingId, plan: SendPlan) -> Result<(), MailError> {
        self.move_to(id, plan, true)
    }

    fn move_to(&self, id: OutgoingId, plan: SendPlan, may_repeat: bool) -> Result<(), MailError> {
        if self.reschedule(id, plan.at, Some(plan), may_repeat)? {
            return Ok(());
        }
        let state = self.log.outgoing(id)?.map(|kept| kept.state);
        Err(match state {
            Some(OutgoingState::Unclear) => MailError::MayHaveArrived(id),
            _ => MailError::TooLate(id),
        })
    }

    fn reschedule(
        &self,
        id: OutgoingId,
        send_after: DateTime<Utc>,
        plan: Option<SendPlan>,
        may_repeat: bool,
    ) -> Result<bool, MailError> {
        self.endings.write(self.log.as_ref(), None)?;
        // Its date is the one at which it goes out. A message that may have
        // arrived stays the same to the last byte.
        let raw = self.log.outgoing(id)?.and_then(|kept| {
            let is_doubted = kept.state == OutgoingState::Unclear
                || matches!(kept.result, Some(SendResult::Unclear { .. }));
            (!is_doubted).then(|| redated(&kept.content.mail.raw, send_after))
        });
        let raw = raw.as_deref();
        Ok(self.log.reschedule(id, send_after, plan, raw, may_repeat)?)
    }

    /// Call it once at the start, before the first `run`. Returns the messages
    /// that wait for a decision of the user.
    pub fn after_restart(&self) -> Result<Vec<Outgoing>, MailError> {
        Ok(self.log.after_restart(Utc::now())?)
    }

    /// Sends everything that is due, asks the Sent folder about unclear
    /// messages, files missing copies, and returns when to come again. Without
    /// network the messages stay and are due again later.
    ///
    /// Several calls may run at the same time, but only on one `PostRoom`: use
    /// one value in one process. Two would never send a message twice, yet both
    /// could file a copy of it. Do not wait for one call before the next message
    /// that is due: it may still be uploading a copy.
    /// Dropping the future does not interrupt a message that is going out.
    pub async fn run(
        &self,
        accounts: &[Account],
        credentials: &Arc<Credentials>,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        // What is known already must not be lost behind what comes now.
        let endings = self.endings.clone();
        with_log(&self.log, move |log| endings.write(log, None)).await?;
        let clerk = Arc::new(Clerk {
            log: self.log.clone(),
            endings: self.endings.clone(),
            sender: self.sender,
            sent: self.sent.clone(),
            accounts: accounts.to_vec(),
            credentials: credentials.clone(),
        });
        // Tasks of their own: a message that is taken must be brought to an end.
        let shifts = (0..AT_ONCE).map(|_| tokio::spawn(clerk.clone().work()));
        for shift in join_all(shifts).await {
            shift.map_err(|_| MailError::Interrupted)??;
        }
        let later = {
            let _turn = self.desk.lock().await;
            let unclear = self.settle_unclear(&clerk).await?;
            let unfiled = self.file_copies(&clerk).await?;
            unclear.into_iter().chain(unfiled).min()
        };
        let next = with_log(&self.log, |log| log.next_at()).await?;
        // Another run may have met a full disk meanwhile.
        let owed = self.endings.next(Utc::now());
        Ok(next.into_iter().chain(later).chain(owed).min())
    }
}

/// Uses the log on a blocking worker.
async fn with_log<T: Send + 'static>(
    log: &Arc<dyn OutboxLog>,
    work: impl FnOnce(&dyn OutboxLog) -> Result<T, PortError> + Send + 'static,
) -> Result<T, MailError> {
    let log = log.clone();
    Ok(off_thread(move || work(log.as_ref())).await??)
}
