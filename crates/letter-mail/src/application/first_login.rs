//! The first login of a mailbox: under which names its servers know the user,
//! and whether mail can be sent.

use std::time::Duration;

use letter_accounts::{Account, Credential};

use crate::{
    domain::{
        error::MailError,
        health::FailureKind,
        outgoing::{Refused, SendResult},
    },
    infrastructure::{
        imap::{ImapConnection, Patience},
        smtp::{SmtpPatience, SmtpSender},
    },
};

/// Somebody waits for the answer, and some networks swallow connections to
/// servers for sending.
const SENDING: Duration = Duration::from_secs(10);
/// Words of a server are shown to people.
const LONGEST_ANSWER: usize = 400;

/// Tries a mailbox before it is saved.
#[derive(Debug, Clone, Copy)]
pub struct FirstLogin {
    pub imap: Patience,
    pub smtp: SmtpPatience,
}

impl Default for FirstLogin {
    fn default() -> Self {
        Self {
            imap: Patience::default(),
            smtp: SmtpPatience {
                connect: SENDING,
                command: SENDING,
                ..SmtpPatience::default()
            },
        }
    }
}

/// A mailbox that can be read.
#[derive(Debug)]
pub struct Admitted {
    /// With the user names that were accepted.
    pub account: Account,
    /// Why nothing can be sent, if that is so. Mail is read all the same.
    pub sending: Result<(), SendResult>,
}

impl FirstLogin {
    /// Fails only when mail cannot be read.
    pub async fn run(
        self,
        account: Account,
        credential: &Credential,
    ) -> Result<Admitted, MailError> {
        self.run_with(account, credential, Some(credential)).await
    }

    /// The same when the server for sending has a password of its own. It is
    /// not asked when nobody knows that one.
    pub async fn run_with(
        self,
        account: Account,
        credential: &Credential,
        for_sending: Option<&Credential>,
    ) -> Result<Admitted, MailError> {
        let mut account = self.receiving(account, credential).await?;
        let sending = match for_sending {
            Some(credential) => self.sending(&mut account, credential).await,
            None => Ok(()),
        };
        Ok(Admitted { account, sending })
    }

    /// The account under the first name that the server for receiving takes.
    /// Another name is tried only after a refusal: a broken line says nothing
    /// about the name, and every login more brings a lockout closer.
    async fn receiving(
        self,
        mut account: Account,
        credential: &Credential,
    ) -> Result<Account, MailError> {
        let mut names = account.imap_names().into_iter().peekable();
        loop {
            if let Some(name) = names.next() {
                account.imap.username = name;
            }
            let opened = ImapConnection::open_with(&account.imap, credential, self.imap).await;
            match opened {
                Ok(connection) => {
                    connection.close().await;
                    return Ok(account);
                }
                Err(error) if names.peek().is_some() && may_be_the_name(&error) => {
                    tracing::debug!("the server refused the first user name");
                }
                Err(MailError::Authentication(words)) => {
                    return Err(MailError::Authentication(presentable(&words)));
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn sending(
        self,
        account: &mut Account,
        credential: &Credential,
    ) -> Result<(), SendResult> {
        let sender = SmtpSender {
            patience: self.smtp,
        };
        let chosen = account.smtp.username.clone();
        let mut outcome = Ok(());
        for name in account.smtp_names() {
            account.smtp.username = name;
            outcome = sender.check(account, credential).await;
            let is_refused = matches!(
                outcome,
                Err(SendResult::Refused {
                    what: Refused::Password,
                    ..
                })
            );
            if !is_refused {
                break;
            }
        }
        if outcome.is_err() {
            account.smtp.username = chosen;
        }
        outcome
    }
}

/// Whether the server may know the user under another name. One that asks for
/// an app password knows this one.
fn may_be_the_name(error: &MailError) -> bool {
    matches!(error, MailError::Authentication(_))
        && FailureKind::of(error) != FailureKind::AppPasswordNeeded
}

/// The words of a server as people can read them.
fn presentable(words: &str) -> String {
    let printable = words.chars().filter(|it| !it.is_control());
    printable.take(LONGEST_ANSWER).collect()
}
