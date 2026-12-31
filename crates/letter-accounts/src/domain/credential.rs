use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::secret_store::SecretError;

/// How an account proves who it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignIn {
    #[default]
    Password,
    /// The user signs in on Microsoft's page. Its servers refuse passwords.
    Microsoft,
    /// The user signs in on Google's page. App passwords work as well.
    Google,
}

impl SignIn {
    /// What the server of an account expects at least.
    pub fn for_server(host: &str) -> Self {
        let host = host.to_lowercase();
        let is_microsoft = ["outlook.com", "office365.com"]
            .iter()
            .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")));
        if is_microsoft {
            Self::Microsoft
        } else {
            Self::Password
        }
    }

    pub fn is_password(&self) -> bool {
        *self == Self::Password
    }
}

/// What a mail server is shown at login.
#[derive(Debug, Clone)]
pub enum Credential {
    Password(SecretString),
    /// Valid for about an hour.
    AccessToken(SecretString),
}

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error(transparent)]
    Secret(#[from] SecretError),
    #[error("Letter is not registered with the provider: no client id is set")]
    NotRegistered,
    #[error("the provider asks to sign in again")]
    SignInAgain,
    #[error("the server for sending wants a password of its own")]
    NoSendingPassword,
    #[error("{0} signed in instead of the owner of the account")]
    OtherUser(String),
    /// Only the name that opened the mailbox until now speaks against the user.
    #[error("{user} signed in instead of {expected}")]
    UnexpectedUser { user: String, expected: String },
    #[error("nobody signed in within the time allowed")]
    SignInTimeout,
    #[error("the provider refused the sign-in: {0}")]
    Refused(String),
    #[error("the user or the provider ended the sign-in")]
    Declined,
    #[error("the provider does not know this client id and secret")]
    UnknownProgram,
    #[error("the administrator of the account does not allow Letter")]
    BlockedByAdministrator,
    #[error("the user did not grant access to mail")]
    NoMailAccess,
    #[error("cannot reach the sign-in service: {0}")]
    Unreachable(String),
    #[error("cannot receive the browser's answer: {0}")]
    Listener(#[from] std::io::Error),
}
