//! What is left to do after the sending: doubts and copies.

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::Account;

use super::{PostRoom, clerk::Clerk, with_log};
use crate::domain::{
    error::MailError,
    outgoing::{Filing, Outgoing, OutgoingState, SendResult, SentCopies},
};

/// How long a provider that files sent mail is asked about an unclear message.
const PROVIDER_ASKED_FOR: TimeDelta = TimeDelta::days(1);
/// The same for others, which may do so without being known for it.
const OTHERS_ASKED_FOR: TimeDelta = TimeDelta::minutes(5);

impl PostRoom {
    /// Looks for unclear messages in the Sent folder. One that is there was
    /// sent. One that is not there proves nothing and stays unclear.
    pub(super) async fn settle_unclear(
        &self,
        clerk: &Clerk,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        let mut unsent = with_log(&self.log, |log| log.unsent()).await?;
        unsent.retain(|mail| mail.state == OutgoingState::Unclear);
        let mut next = None;
        for mail in unsent {
            let Some(account) = clerk.account(&mail.content.account) else {
                continue;
            };
            let now = Utc::now();
            if self.pauses.is_due(&mail, now) {
                if self.was_sent(clerk, account, &mail).await {
                    let sent = SendResult::Accepted;
                    let rfc_id = mail.content.mail.rfc_id;
                    with_log(&self.log, move |log| log.finish(&rfc_id, now, &sent, now)).await?;
                    continue;
                }
                let limit = match SentCopies::of(account) {
                    SentCopies::ByLetter => OTHERS_ASKED_FOR,
                    SentCopies::ByProvider | SentCopies::ByProviderRenamed => PROVIDER_ASKED_FOR,
                };
                self.pauses.wait(&mail, now, limit);
            }
            next = next.into_iter().chain(self.pauses.next(&mail)).min();
        }
        Ok(next)
    }

    async fn was_sent(&self, clerk: &Clerk, account: &Account, mail: &Outgoing) -> bool {
        let looked = async {
            let credential = clerk.credentials.of(account).await?;
            let rfc_id = &mail.content.mail.rfc_id;
            self.sent.holds(account, &credential, rfc_id).await
        };
        looked.await.unwrap_or_else(|error| {
            tracing::warn!(%error, "an unclear message could not be looked for");
            false
        })
    }

    /// Files the copies of sent messages. A failure must not look like a failed
    /// send, or the user would send the message again.
    pub(super) async fn file_copies(
        &self,
        clerk: &Clerk,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        let mut next = None;
        for mail in with_log(&self.log, |log| log.unfiled()).await? {
            let Some(account) = clerk.account(&mail.content.account) else {
                continue;
            };
            let now = Utc::now();
            if self.pauses.is_due(&mail, now) {
                match self.file(clerk, account, &mail).await {
                    Ok(filing) => {
                        with_log(&self.log, move |log| log.filed(mail.id, filing)).await?;
                        continue;
                    }
                    Err(error) => tracing::warn!(%error, "sent, but no copy was filed yet"),
                }
                self.pauses.wait(&mail, now, TimeDelta::MAX);
            }
            next = next.into_iter().chain(self.pauses.next(&mail)).min();
        }
        Ok(next)
    }

    async fn file(
        &self,
        clerk: &Clerk,
        account: &Account,
        mail: &Outgoing,
    ) -> Result<Filing, MailError> {
        let credential = clerk.credentials.of(account).await?;
        let id = mail.id;
        let Some(mail) = with_log(&self.log, move |log| log.outgoing(id)).await? else {
            return Ok(Filing::Done);
        };
        // Another process filed it, so the source is gone.
        if mail.filing != Filing::Waiting {
            return Ok(mail.filing);
        }
        self.sent
            .file(account, &credential, &mail.content.mail)
            .await
    }
}
