//! Brings one message after the other to its server.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{
    Account, AccountId, Credential, CredentialError, Credentials, SecretError, SignIn,
};

use super::{
    copies::SentFolder,
    endings::{Ending, Endings},
    with_log,
};
use crate::{
    application::ports::outbox::OutboxLog,
    domain::{
        error::MailError,
        outgoing::{Outgoing, OutgoingMail, Refused, SendResult},
    },
    infrastructure::smtp::SmtpSender,
};

/// Seconds until a message is tried again that did not go out, after the first
/// attempt, the second and so on. The last one repeats.
const RETRIES: [i64; 6] = [30, 60, 120, 300, 600, 900];

/// The store of the passwords is asked again so soon. It costs nothing, and the
/// user has just unlocked it perhaps.
const KEYS_LOCKED: TimeDelta = TimeDelta::seconds(30);

pub(super) struct Clerk {
    pub log: Arc<dyn OutboxLog>,
    pub endings: Arc<Endings>,
    pub sender: SmtpSender,
    pub sent: SentFolder,
    pub accounts: Vec<Account>,
    pub credentials: Arc<Credentials>,
}

impl Clerk {
    /// Works until nothing is due.
    pub async fn work(self: Arc<Self>) -> Result<(), MailError> {
        while let Some(mail) = with_log(&self.log, |log| log.take(Utc::now())).await? {
            let result = self.attempt(&mail).await;
            tracing::debug!(id = mail.id.0, "an attempt to send ended");
            let now = Utc::now();
            let ending = Ending {
                rfc_id: mail.content.mail.rfc_id,
                at: now,
                retry_at: match result {
                    SendResult::KeysLocked => now + KEYS_LOCKED,
                    _ => next_attempt(mail.attempts, now),
                },
                result,
            };
            // If this fails, the message stays "being sent" until a later run
            // writes it down. The next start of the program would make it
            // unclear. It cannot go out twice.
            let endings = self.endings.clone();
            with_log(&self.log, move |log| endings.write(log, Some(ending))).await?;
        }
        Ok(())
    }

    pub fn account(&self, id: &AccountId) -> Option<&Account> {
        self.accounts.iter().find(|account| account.id == *id)
    }

    async fn attempt(&self, mail: &Outgoing) -> SendResult {
        let Some(account) = self.account(&mail.content.account) else {
            return SendResult::Refused {
                what: Refused::Account,
                reason: format!("the account {} was removed", mail.content.account),
            };
        };
        let letter = &mail.content.mail;
        // An earlier attempt may have got through after all.
        if mail.attempts > 1 {
            match self.credentials.of(account).await {
                Ok(credential) if self.is_in_sent(account, &credential, letter).await => {
                    return SendResult::Accepted;
                }
                Ok(_) => {}
                Err(error) => return without_credential(&error),
            }
        }
        let credential = match self.credentials.for_sending(account).await {
            Ok(credential) => credential,
            Err(error) => return without_credential(&error),
        };
        // From here on the end of the program leaves a doubt.
        let id = mail.id;
        if let Err(error) = with_log(&self.log, move |log| log.depart(id)).await {
            let reason = error.to_string();
            return SendResult::NotNow { reason };
        }
        let result = self.sender.transmit(account, &credential, letter).await;
        let is_token_refused = account.sign_in != SignIn::Password
            && matches!(
                result,
                SendResult::Refused {
                    what: Refused::Password,
                    ..
                }
            );
        if !is_token_refused {
            return result;
        }
        // It may have ended early. Nothing went out, so one more try is safe.
        self.credentials.forget_token(&account.id);
        match self.credentials.for_sending(account).await {
            Ok(credential) => self.sender.transmit(account, &credential, letter).await,
            Err(error) => without_credential(&error),
        }
    }

    async fn is_in_sent(
        &self,
        account: &Account,
        credential: &Credential,
        letter: &OutgoingMail,
    ) -> bool {
        let found = self.sent.holds(account, credential, &letter.rfc_id).await;
        found.unwrap_or_else(|error| {
            tracing::debug!(%error, "the Sent folder could not be asked");
            false
        })
    }
}

fn next_attempt(attempts: u32, now: DateTime<Utc>) -> DateTime<Utc> {
    let index = usize::try_from(attempts.saturating_sub(1)).unwrap_or(usize::MAX);
    now + TimeDelta::seconds(RETRIES[index.min(RETRIES.len() - 1)])
}

/// Nothing went out. Only trouble that can pass by itself is worth a new try.
fn without_credential(error: &CredentialError) -> SendResult {
    let reason = error.to_string();
    match error {
        CredentialError::Secret(SecretError::Locked) => SendResult::KeysLocked,
        CredentialError::Unreachable(_)
        | CredentialError::Listener(_)
        | CredentialError::Secret(SecretError::Unavailable(_)) => SendResult::NotNow { reason },
        _ => SendResult::Refused {
            what: Refused::Password,
            reason,
        },
    }
}
