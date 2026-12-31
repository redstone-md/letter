//! Why a mailbox is not connected, or cannot send.

use letter_accounts::{Account, Credential, SecretError, SignIn};
use letter_mail::{Admitted, FailureKind, FirstLogin, ImapConnection, MailError, SendResult};
use rust_i18n::t;

use crate::shared::errors::describe;

/// Why an account is not connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub words: String,
    /// The servers were found and did not accept the password.
    pub is_login: bool,
    /// `None` for something that Letter saw without asking a server.
    pub kind: Option<FailureKind>,
    /// What the server said when it refused the login, in its own words.
    pub answer: Option<String>,
}

impl Refusal {
    pub(super) fn of(error: &anyhow::Error) -> Self {
        let mail = error.downcast_ref::<MailError>();
        let kind = match mail {
            Some(error) => FailureKind::of(error),
            None if error.is::<SecretError>() => FailureKind::KeyStore,
            None => FailureKind::Other,
        };
        Self {
            words: describe(error),
            is_login: mail.is_some() && kind.needs_user(),
            kind: Some(kind),
            answer: match mail {
                Some(MailError::Authentication(words)) => Some(words.clone()),
                _ => None,
            },
        }
    }

    /// Something that Letter sees without asking a server.
    pub fn of_entry(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            is_login: false,
            kind: None,
            answer: None,
        }
    }
}

/// Hands an error on as words instead of showing it to the user at once.
pub(super) async fn told<T>(
    work: impl Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<Result<T, Refusal>> {
    Ok(work.await.map_err(|error| {
        tracing::warn!(%error, "an account was not accepted");
        Refusal::of(&error)
    }))
}

/// Signs in to both servers of an account that is not saved yet.
pub(super) async fn enter(account: Account, credential: &Credential) -> anyhow::Result<Admitted> {
    // Microsoft lets programs send only where an administrator allowed it, and
    // says so with the first letter.
    if account.sign_in == SignIn::Microsoft {
        let connection = ImapConnection::open(&account.imap, credential).await?;
        connection.close().await;
        let sending = Ok(());
        return Ok(Admitted { account, sending });
    }
    Ok(FirstLogin::default().run(account, credential).await?)
}

/// Why nothing can be sent from an account that is read: for a notice, and in
/// short for the row of the mailbox.
pub(super) fn sending_words(account: &Account, fault: &SendResult) -> (String, String) {
    let host = &account.smtp.host;
    let address = &account.address;
    tracing::warn!(host, ?fault, "mail cannot be sent from a new account");
    if matches!(fault, SendResult::Refused { .. }) {
        return (
            t!("sending_check.refused", account = address, host = host).into_owned(),
            t!("sending_check.refused_short", host = host).into_owned(),
        );
    }
    (
        t!("sending_check.no_answer", account = address, host = host).into_owned(),
        t!("sending_check.no_answer_short", host = host).into_owned(),
    )
}
