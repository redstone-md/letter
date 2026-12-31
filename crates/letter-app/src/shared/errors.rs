use letter_accounts::{AccountError, CredentialError, SecretError};
use letter_attention::PortError;
use letter_mail::{FailureKind, MailError, is_disk_full};
use letter_modules::ModuleError;
use letter_work::WorkError;
use rust_i18n::t;

use crate::app::{dispatch::ActLost, triage::Fault};

/// Explains an error in the user's language. Behind a frame in that
/// language rare technical errors keep their English text, which is also what a
/// bug report needs.
pub fn describe(error: &anyhow::Error) -> String {
    if is_disk_full(error.as_ref()) {
        return t!("error.disk_full").into_owned();
    }
    let known = if let Some(error) = error.downcast_ref::<MailError>() {
        describe_mail(error)
    } else if error.is::<ActLost>() {
        Some(t!("error.act_lost").into_owned())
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
    } else if let Some(error) = error.downcast_ref::<PortError>() {
        describe_port(error)
    } else {
        None
    };
    known.unwrap_or_else(|| t!("error.technical", reason = error).into_owned())
}

fn describe_mail(error: &MailError) -> Option<String> {
    let text = match error {
        MailError::Connection { host, source } => {
            // The words of the system are English, and the log keeps them.
            let reason = if source.to_string().contains("InvalidContentType") {
                t!("error.no_tls")
            } else {
                t!(format!("failure.{}", FailureKind::of(error).as_str()))
            };
            t!("error.connection", host = host, reason = reason)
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
        MailError::Port(error) => return describe_port(error),
        MailError::NotUndoable => t!("error.not_undoable"),
        MailError::OnlyByUser => t!("error.only_by_user"),
        MailError::AlreadyPosted(_) => t!("error.already_posted"),
        MailError::Interrupted => t!("error.interrupted"),
        MailError::MessageNotFound(_) => t!("error.message_gone"),
        MailError::UnknownFolder(name) => t!("error.no_folder", name = name),
        MailError::FolderNotFound(role) => {
            let name = t!(format!("folder.{}", role.as_str()));
            t!("error.no_folder", name = name)
        }
        _ => return None,
    };
    Some(text.into_owned())
}

fn describe_credential(error: &CredentialError) -> Option<String> {
    let text = match error {
        CredentialError::Secret(error) => return Some(describe_secret(error)),
        CredentialError::NotRegistered => t!("error.not_registered"),
        CredentialError::SignInAgain => t!("error.sign_in_again"),
        CredentialError::NoSendingPassword => t!("error.no_sending_password"),
        CredentialError::NoMailAccess => t!("error.no_mail_access"),
        CredentialError::Declined => t!("error.sign_in_declined"),
        CredentialError::UnknownProgram => t!("error.unknown_program"),
        CredentialError::BlockedByAdministrator => t!("error.administrator"),
        CredentialError::OtherUser(user) => t!("error.other_user", user = user),
        CredentialError::UnexpectedUser { user, expected } => {
            t!("error.unexpected_user", user = user, expected = expected)
        }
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
        Fault::Port(error) => describe_port(error),
        Fault::Work(WorkError::ReadOnly { needed }) => {
            Some(t!("error.newer_program", version = needed).into_owned())
        }
        Fault::Work(reason) => Some(t!("error.store", reason = reason).into_owned()),
        Fault::Storage(_) => None,
    }
}

fn describe_port(error: &PortError) -> Option<String> {
    let text = match error {
        PortError::ReadOnly { needed } => t!("error.newer_program", version = needed),
        PortError::Unavailable(reason) => t!("error.store", reason = reason),
        PortError::NotFound(_) => return None,
    };
    Some(text.into_owned())
}
