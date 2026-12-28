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
}

impl SignIn {
    /// What the server of an account expects.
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
    #[error("Letter is not registered with Microsoft: no application id is set")]
    NotRegistered,
    #[error("Microsoft asks to sign in again")]
    SignInAgain,
    #[error("{0} signed in instead of the owner of the account")]
    OtherUser(String),
    #[error("nobody signed in within the time allowed")]
    SignInTimeout,
    #[error("Microsoft refused the sign-in: {0}")]
    Refused(String),
    #[error("cannot reach the sign-in service: {0}")]
    Unreachable(String),
    #[error("cannot receive the browser's answer: {0}")]
    Listener(#[from] std::io::Error),
}
