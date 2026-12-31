//! Why a mailbox is not connected, or cannot send.

use letter_accounts::{
    Account, Credential, CredentialError, Passwords, SecretError, SecretKey, SecretStore,
    SendingPassword, SignIn,
};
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
    /// What the page in the browser ended with.
    pub ending: Option<Ending>,
}

/// An end of a sign-in in the browser that decides what comes next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    Timeout,
    /// This user signed in, and nobody can tell whether the mailbox is theirs.
    Unexpected(String),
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
            ending: match error.downcast_ref::<CredentialError>() {
                Some(CredentialError::SignInTimeout) => Some(Ending::Timeout),
                Some(CredentialError::UnexpectedUser { user, .. }) => {
                    Some(Ending::Unexpected(user.clone()))
                }
                _ => None,
            },
        }
    }

    /// Nobody came back from the page, so the user may not be there.
    pub fn is_timeout(&self) -> bool {
        self.ending == Some(Ending::Timeout)
    }

    /// After a sign-in in the browser there is no password to look at.
    pub(super) fn after_browser(self) -> Self {
        if !self.is_login {
            return self;
        }
        Self {
            words: t!("error.mail_after_sign_in").into_owned(),
            is_login: false,
            answer: None,
            ..self
        }
    }

    /// Something that Letter sees without asking a server.
    pub fn of_entry(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            is_login: false,
            kind: None,
            answer: None,
            ending: None,
        }
    }
}

/// Hands an error on as words instead of showing it to the user at once.
pub(super) async fn told<T>(
    work: impl Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<Result<T, Refusal>> {
    Ok(work.await.map_err(|error| {
        let refusal = Refusal::of(&error);
        // The words of a server may repeat what somebody typed.
        tracing::warn!(kind = ?refusal.kind, "an account was not accepted");
        refusal
    }))
}

/// Signs in with passwords and keeps those that were accepted.
pub(super) async fn enter_with(
    mut account: Account,
    mut passwords: Passwords,
    secrets: &dyn SecretStore,
) -> anyhow::Result<Admitted> {
    if passwords.kind() == SendingPassword::Own && passwords.sending().is_none() {
        let receiving = passwords.receiving;
        passwords = match secrets.get(&SecretKey::sending(&account.id)) {
            Ok(own) => Passwords::different(receiving, own),
            Err(_) => Passwords::only_receiving(receiving),
        };
    }
    account.sending_password = passwords.kind();
    let receiving = Credential::Password(passwords.receiving.clone());
    let sending = passwords.sending().cloned().map(Credential::Password);
    let login = FirstLogin::default();
    let login = login.run_with(account, &receiving, sending.as_ref());
    let admitted = login.await?;
    let id = &admitted.account.id;
    secrets.set(&SecretKey::account(id), passwords.receiving.clone())?;
    let own = passwords.sending().filter(|_| !passwords.kind().is_same());
    match own {
        Some(own) => secrets.set(&SecretKey::sending(id), own.clone())?,
        None => secrets.remove(&SecretKey::sending(id))?,
    }
    Ok(admitted)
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

/// Why nothing can be sent from an account that is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendingFault {
    /// For a notice, with the address of the mailbox.
    pub notice: String,
    /// For the row of the mailbox.
    pub short: String,
}

impl SendingFault {
    pub(super) fn of(account: &Account, sending: &Result<(), SendResult>) -> Option<Self> {
        let host = &account.smtp.host;
        let address = &account.address;
        let is_refused = matches!(sending, Err(SendResult::Refused { .. }));
        let is_unknown = account.sending_password == SendingPassword::Unknown;
        if sending.is_ok() && !is_unknown {
            return None;
        }
        tracing::warn!(host, is_refused, is_unknown, "a new account cannot send");
        let (notice, short) = if is_unknown {
            (
                t!("sending_check.unknown", account = address, host = host),
                t!("sending_check.unknown_short", host = host),
            )
        } else if is_refused {
            (
                t!("sending_check.refused", account = address, host = host),
                t!("sending_check.refused_short", host = host),
            )
        } else {
            (
                t!("sending_check.no_answer", account = address, host = host),
                t!("sending_check.no_answer_short", host = host),
            )
        };
        Some(Self {
            notice: notice.into_owned(),
            short: short.into_owned(),
        })
    }
}
