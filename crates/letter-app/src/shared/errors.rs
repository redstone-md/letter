use letter_accounts::{AccountError, CredentialError, SecretError};
use letter_attention::PortError;
use letter_mail::{FailureKind, MailError, is_disk_full};
use letter_modules::ModuleError;
use letter_work::WorkError;
use rust_i18n::t;

use crate::app::triage::Fault;

/// A move that failed. When the server refused it, the mail is where it was.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct NotMoved(#[from] pub MailError);

/// Explains an error in the user's language. Rare technical errors keep their
/// English text, which is also what a bug report needs.
pub fn describe(error: &anyhow::Error) -> String {
    if is_disk_full(error.as_ref()) {
        return t!("error.disk_full").into_owned();
    }
    let known = if let Some(error) = error.downcast_ref::<MailError>() {
        describe_mail(error)
    } else if let Some(NotMoved(error)) = error.downcast_ref::<NotMoved>() {
        describe_move(error)
    } else if let Some(error) = error.downcast_ref::<CredentialError>() {
        describe_credential(error)
    } else if let Some(error) = error.downcast_ref::<SecretError>() {
        Some(describe_secret(error))
    } else if let Some(error) = error.downcast_ref::<AccountError>() {
        Some(describe_account(error))
    } else if let Some(error) = error.downcast_ref::<ModuleError>() {
        describe_module(error)
    } else if let Some(error) = error.downcast_ref::<Fault>() {
        describe_fault(error)
    } else {
        None
    };
    known.unwrap_or_else(|| error.to_string())
}

fn describe_move(error: &MailError) -> Option<String> {
    match error {
        MailError::Busy { reason, .. } | MailError::Refused(reason) => {
            Some(t!("error.not_moved", reason = reason).into_owned())
        }
        _ => describe_mail(error),
    }
}

fn describe_mail(error: &MailError) -> Option<String> {
    let text = match error {
        MailError::Connection { host, source } => {
            t!("error.connection", host = host, reason = source)
        }
        MailError::InvalidHost(host) => t!("error.host", host = host),
        MailError::Timeout { host } => t!("error.timeout", host = host),
        // What the server says is English and seldom helps; the log keeps it.
        MailError::Authentication(_) => match FailureKind::of(error) {
            FailureKind::AppPasswordNeeded => t!("error.login_app_password"),
            FailureKind::ImapDisabled => t!("error.login_imap"),
            _ => t!("error.login"),
        },
        MailError::Busy { reason, .. } => t!("error.busy", reason = reason),
        MailError::Refused(reason) => t!("error.refused", reason = reason),
        MailError::Imap(reason) => t!("error.imap", reason = reason),
        MailError::Smtp(reason) => t!("error.smtp", reason = reason),
        MailError::InvalidDraft(reason) => t!("error.draft", reason = reason),
        MailError::NotOnServer => t!("error.not_on_server"),
        MailError::Credential(error) => return describe_credential(error),
        _ => return None,
    };
    Some(text.into_owned())
}

fn describe_credential(error: &CredentialError) -> Option<String> {
    let text = match error {
        CredentialError::Secret(error) => return Some(describe_secret(error)),
        CredentialError::NotRegistered => t!("error.not_registered"),
        CredentialError::SignInAgain => t!("error.sign_in_again"),
        CredentialError::NoMailAccess => t!("error.no_mail_access"),
        CredentialError::OtherUser(user) => t!("error.other_user", user = user),
        CredentialError::SignInTimeout => t!("error.sign_in_timeout"),
        CredentialError::Refused(reason) => t!("error.sign_in_refused", reason = reason),
        CredentialError::Unreachable(reason) => {
            t!("error.sign_in_unreachable", reason = reason)
        }
        CredentialError::Listener(_) => return None,
    };
    Some(text.into_owned())
}

fn describe_secret(error: &SecretError) -> String {
    match error {
        SecretError::Missing(_) => t!("error.no_secret"),
        SecretError::Locked => t!("error.keychain_locked"),
        SecretError::Unavailable(reason) => t!("error.keychain", reason = reason),
    }
    .into_owned()
}

fn describe_account(error: &AccountError) -> String {
    match error {
        AccountError::InvalidAddress(address) => t!("error.address", address = address),
        AccountError::MissingHost => t!("error.no_host"),
        AccountError::UnencryptedRemote(host) => t!("error.unencrypted", host = host),
    }
    .into_owned()
}

fn describe_module(error: &ModuleError) -> Option<String> {
    let text = match error {
        ModuleError::Launch(reason) => t!("error.module_launch", reason = reason),
        ModuleError::Timeout => t!("error.module_timeout"),
        ModuleError::Watch(_) => t!("error.module_watch"),
        ModuleError::Failed(reason) => t!("error.module_failed", reason = reason),
        _ => return None,
    };
    Some(text.into_owned())
}

fn describe_fault(error: &Fault) -> Option<String> {
    match error {
        Fault::Mail(error) => describe_mail(error),
        Fault::Port(PortError::ReadOnly { needed })
        | Fault::Work(WorkError::ReadOnly { needed }) => {
            Some(t!("error.newer_program", version = needed).into_owned())
        }
        Fault::Port(PortError::Unavailable(reason)) => {
            Some(t!("error.store", reason = reason).into_owned())
        }
        Fault::Work(reason) => Some(t!("error.store", reason = reason).into_owned()),
        Fault::Port(PortError::NotFound(_)) | Fault::Storage(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_move_says_where_the_mail_is_in_the_words_of_the_server() {
        let full = MailError::Busy {
            kind: FailureKind::MailboxFull,
            reason: "mailbox is full".into(),
        };
        let text = describe(&NotMoved(full).into());
        assert_eq!(
            text,
            "The mail stayed where it was. The mail server answered: mailbox is full"
        );
    }
}
