use std::time::{Duration, Instant};

use oauth2::{StandardTokenResponse, TokenResponse, basic::BasicTokenType};
use secrecy::SecretString;

use super::claims::IdentityFields;
use crate::domain::{
    account::{Account, AccountError},
    endpoint::{Endpoint, Security},
};

/// A token is renewed this long before it expires.
const MARGIN: Duration = Duration::from_secs(5 * 60);
/// What Microsoft promises when an answer does not say.
const USUAL_LIFETIME: Duration = Duration::from_secs(60 * 60);

pub(super) type Tokens = StandardTokenResponse<IdentityFields, BasicTokenType>;
#[derive(Debug, Clone)]
pub struct AccessToken {
    pub(crate) secret: SecretString,
    expires: Instant,
}

impl AccessToken {
    pub(crate) fn is_fresh(&self) -> bool {
        Instant::now() + MARGIN < self.expires
    }

    pub fn secret(&self) -> &SecretString {
        &self.secret
    }
}

/// The result of a sign-in, before it is checked against the mail server.
#[derive(Debug, Clone)]
pub struct SignedIn {
    pub access: AccessToken,
    pub refresh: SecretString,
    /// The name and the address Microsoft knows the user by.
    pub name: String,
    pub username: String,
    pub(super) is_personal: bool,
}

impl SignedIn {
    /// The account to add. Without an address, the one that signed in is used.
    pub fn account(&self, name: &str, address: &str) -> Result<Account, AccountError> {
        let or = |given: &str, known: &str| {
            let given = given.trim();
            if given.is_empty() { known } else { given }.to_owned()
        };
        let smtp = if self.is_personal {
            "smtp-mail.outlook.com"
        } else {
            "smtp.office365.com"
        };
        let address = or(address, &self.username);
        let username = or(&self.username, &address);
        Account::new(
            &or(name, &self.name),
            &address,
            Endpoint::new("outlook.office365.com", 993, Security::Tls, &username),
            Endpoint::new(smtp, 587, Security::StartTls, &username),
        )
    }
}

pub(crate) struct Renewed {
    pub access: AccessToken,
    /// Microsoft replaces the refresh token with every use.
    pub refresh: Option<SecretString>,
}

pub(super) fn access_token(tokens: &Tokens) -> AccessToken {
    let lifetime = tokens.expires_in().unwrap_or(USUAL_LIFETIME);
    AccessToken {
        secret: tokens.access_token().secret().clone().into(),
        expires: Instant::now() + lifetime,
    }
}

pub(super) fn refresh_token(tokens: &Tokens) -> Option<SecretString> {
    tokens
        .refresh_token()
        .map(|token| token.secret().clone().into())
}
