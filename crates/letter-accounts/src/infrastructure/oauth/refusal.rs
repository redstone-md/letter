//! Why a provider let nobody in.

use oauth2::{
    RequestTokenError,
    basic::{BasicErrorResponse, BasicErrorResponseType},
};

use crate::domain::credential::{CredentialError, SignIn};

type TokenError = RequestTokenError<reqwest::Error, BasicErrorResponse>;

/// What a code of a provider means. The words beside it are English, and for
/// the usual codes of Google they do not say what to do.
pub(super) fn refused(service: SignIn, code: &str, reason: &str) -> CredentialError {
    match (service, code) {
        (SignIn::Google, "access_denied") => CredentialError::Declined,
        (SignIn::Google, "invalid_client" | "unauthorized_client" | "deleted_client") => {
            CredentialError::UnknownProgram
        }
        (SignIn::Google, "admin_policy_enforced") => CredentialError::BlockedByAdministrator,
        _ => {
            let words = if reason.is_empty() { code } else { reason };
            CredentialError::Refused(readable(words))
        }
    }
}

/// Access ends when the user changes the password or withdraws the consent.
pub(super) fn renewal_error(service: SignIn, error: TokenError) -> CredentialError {
    if let RequestTokenError::ServerResponse(answer) = &error {
        let ended = match answer.error() {
            BasicErrorResponseType::InvalidGrant => true,
            BasicErrorResponseType::Extension(kind) => kind == "interaction_required",
            _ => false,
        };
        if ended {
            return CredentialError::SignInAgain;
        }
    }
    token_error(service, error)
}

pub(super) fn token_error(service: SignIn, error: TokenError) -> CredentialError {
    match error {
        RequestTokenError::ServerResponse(answer) => {
            let reason = answer.error_description().cloned();
            let reason = reason.unwrap_or_else(|| answer.to_string());
            refused(service, answer.error().as_ref(), &reason)
        }
        RequestTokenError::Request(error) => {
            CredentialError::Unreachable(error.without_url().to_string())
        }
        // The answer itself may hold a token and must not be shown.
        RequestTokenError::Parse(error, _) => CredentialError::Unreachable(error.to_string()),
        RequestTokenError::Other(reason) => CredentialError::Unreachable(reason),
    }
}

/// Microsoft ends its reasons with numbers for its own support.
fn readable(reason: &str) -> String {
    let end = reason.find(" Trace ID:").unwrap_or(reason.len());
    reason[..end].trim().to_owned()
}
