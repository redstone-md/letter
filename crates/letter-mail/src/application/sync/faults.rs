//! From an error to the next step of the user or of the program.

use letter_accounts::{CredentialError, SecretError};

use crate::{
    domain::{
        error::MailError,
        health::{Failure, FailureKind},
    },
    infrastructure::storage::is_disk_full,
};

impl Failure {
    pub(crate) fn of(error: &MailError) -> Self {
        let detail = match error {
            MailError::Authentication(words) | MailError::Refused(words) => words.clone(),
            MailError::Busy { reason, .. } => reason.clone(),
            other => other.to_string(),
        };
        Self {
            kind: FailureKind::of(error),
            detail,
        }
    }
}

impl FailureKind {
    pub fn of(error: &MailError) -> Self {
        match error {
            error if is_disk_full(error) => Self::DiskFull,
            MailError::Busy { kind, .. } => *kind,
            MailError::Authentication(words) => Self::of_login(words),
            MailError::Refused(_) => Self::FolderRefused,
            MailError::Timeout { .. } => Self::Timeout,
            MailError::InvalidHost(_) => Self::ServerNotFound,
            MailError::Connection { source, .. } => Self::of_connection(source),
            MailError::Imap(async_imap::error::Error::ConnectionLost) => Self::Offline,
            MailError::Imap(async_imap::error::Error::Io(source)) => match source.kind() {
                // The library reports answers it cannot read this way.
                std::io::ErrorKind::Other => Self::Other,
                _ => Self::of_connection(source),
            },
            MailError::Credential(error) => match error {
                CredentialError::Unreachable(_) => Self::Offline,
                CredentialError::Secret(SecretError::Missing(_)) | CredentialError::SignInAgain => {
                    Self::NotSignedIn
                }
                CredentialError::Secret(SecretError::Locked | SecretError::Unavailable(_)) => {
                    Self::KeyStore
                }
                CredentialError::OtherUser(_)
                | CredentialError::UnexpectedUser { .. }
                | CredentialError::Refused(_)
                | CredentialError::Declined
                | CredentialError::UnknownProgram
                | CredentialError::BlockedByAdministrator
                | CredentialError::NoMailAccess => Self::PasswordRefused,
                _ => Self::Other,
            },
            _ => Self::Other,
        }
    }

    /// Providers explain these cases only in words.
    fn of_login(words: &str) -> Self {
        let words = words.to_lowercase();
        let says = |any: &[&str]| any.iter().any(|word| words.contains(word));
        if says(&[
            "application-specific password",
            "app password",
            "app-specific",
        ]) {
            Self::AppPasswordNeeded
        } else if says(&[
            "not enabled for imap",
            "imap is disabled",
            "imap access is disabled",
        ]) {
            Self::ImapDisabled
        } else {
            Self::PasswordRefused
        }
    }

    fn of_connection(source: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        let words = source.to_string().to_lowercase();
        if source.kind() == ErrorKind::TimedOut {
            Self::Timeout
        } else if words.contains("certificate") {
            Self::CertificateRefused
        } else if words.contains("lookup address") || words.contains("no such host") {
            // Without a network no name is found either, so this alone does
            // not say that the server name is wrong.
            Self::ServerNotFound
        } else {
            Self::Offline
        }
    }

    /// Whether only the user can help. Trying again soon could lock the
    /// account.
    pub fn needs_user(self) -> bool {
        matches!(
            self,
            Self::PasswordRefused
                | Self::NotSignedIn
                | Self::AppPasswordNeeded
                | Self::ImapDisabled
        )
    }
}

/// Whether the server or the provider did not accept the user.
pub(super) fn is_login(error: &MailError) -> bool {
    Failure::of(error).kind.needs_user()
}

/// Whether the connection can go on after this error.
pub(crate) fn is_local(error: &MailError) -> bool {
    matches!(
        error,
        MailError::Refused(_)
            | MailError::Storage(_)
            | MailError::Port(_)
            | MailError::MessageNotFound(_)
            | MailError::NotOnServer
            | MailError::FolderNotFound(_)
    )
}

/// Whether the server sent something that the library cannot read. Asking the
/// same again would end the same way.
pub(super) fn is_unreadable(error: &MailError) -> bool {
    match error {
        MailError::Imap(async_imap::error::Error::Io(source)) => {
            source.kind() == std::io::ErrorKind::Other
        }
        MailError::Imap(async_imap::error::Error::Parse(_)) => true,
        _ => false,
    }
}

/// Why messages did not come. Everything else has nothing to do with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// The answer cannot be read.
    Answer,
    /// The server refused the command and goes on.
    Refusal,
    /// The connection ended or fell silent.
    Line,
}

impl Trouble {
    pub fn of(error: &MailError) -> Option<Self> {
        match error {
            error if is_unreadable(error) => Some(Self::Answer),
            MailError::Refused(_) => Some(Self::Refusal),
            MailError::Timeout { .. }
            | MailError::Imap(
                async_imap::error::Error::ConnectionLost | async_imap::error::Error::Io(_),
            ) => Some(Self::Line),
            _ => None,
        }
    }
}
