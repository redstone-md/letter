//! A mailbox has one password for receiving, and its server for sending may want
//! another one.

use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

/// Which password the server for sending gets. The password itself is never
/// kept here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SendingPassword {
    /// That of the mailbox.
    #[default]
    Same,
    /// One of its own, under `SecretKey::sending`.
    Own,
    /// It belongs to another company and its password is not known. It never
    /// gets that of the mailbox.
    Unknown,
}

impl SendingPassword {
    pub fn is_same(&self) -> bool {
        *self == Self::Same
    }
}

/// The passwords that somebody typed or that another program had saved.
#[derive(Clone)]
pub struct Passwords {
    pub receiving: SecretString,
    /// Only together with `SendingPassword::Own`, where nothing means the one
    /// that is stored already.
    sending: Option<SecretString>,
    kind: SendingPassword,
}

impl Passwords {
    /// One password for both servers.
    pub fn same(password: SecretString) -> Self {
        Self {
            receiving: password,
            sending: None,
            kind: SendingPassword::Same,
        }
    }

    pub fn different(receiving: SecretString, sending: SecretString) -> Self {
        if receiving.expose_secret() == sending.expose_secret() {
            return Self::same(receiving);
        }
        Self {
            receiving,
            sending: Some(sending),
            kind: SendingPassword::Own,
        }
    }

    pub fn only_receiving(password: SecretString) -> Self {
        Self {
            receiving: password,
            sending: None,
            kind: SendingPassword::Unknown,
        }
    }

    /// Another password for receiving, while that for sending stays as it was.
    pub fn renewed(receiving: SecretString, kind: SendingPassword) -> Self {
        Self {
            receiving,
            sending: None,
            kind,
        }
    }

    /// The same for one that was typed over a password of another program.
    pub fn with_receiving(&self, receiving: SecretString) -> Self {
        match (self.kind, &self.sending) {
            (SendingPassword::Own, Some(own)) => Self::different(receiving, own.clone()),
            (kind, _) => Self::renewed(receiving, kind),
        }
    }

    pub fn kind(&self) -> SendingPassword {
        self.kind
    }

    /// `None` when nobody knows it.
    pub fn sending(&self) -> Option<&SecretString> {
        match self.kind {
            SendingPassword::Same => Some(&self.receiving),
            SendingPassword::Own => self.sending.as_ref(),
            SendingPassword::Unknown => None,
        }
    }
}
