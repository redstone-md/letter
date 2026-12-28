use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{credential::SignIn, endpoint::Endpoint, provider::MailProvider};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AccountError {
    #[error("\"{0}\" is not an email address")]
    InvalidAddress(String),
    #[error("a server name is required")]
    MissingHost,
    #[error("{0} would receive the password without encryption")]
    UnencryptedRemote(String),
}

/// Stable identity of an account: its lowercase address.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(String);

impl AccountId {
    pub fn from_address(address: &str) -> Self {
        Self(address.trim().to_lowercase())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    pub name: String,
    pub address: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signature: String,
    #[serde(default, skip_serializing_if = "SignIn::is_password")]
    pub sign_in: SignIn,
    pub imap: Endpoint,
    pub smtp: Endpoint,
}

impl Account {
    pub fn new(
        name: &str,
        address: &str,
        imap: Endpoint,
        smtp: Endpoint,
    ) -> Result<Self, AccountError> {
        let address = address.trim();
        Self::validate_address(address)?;
        let account = Self {
            id: AccountId::from_address(address),
            name: name.trim().to_owned(),
            address: address.to_owned(),
            signature: String::new(),
            sign_in: SignIn::for_server(&imap.host),
            imap,
            smtp,
        };
        account.validate()?;
        Ok(account)
    }

    /// Fills in both servers from the address alone.
    pub fn from_address(name: &str, address: &str) -> Result<Self, AccountError> {
        Self::validate_address(address.trim())?;
        let address = address.trim();
        let (imap, smtp) = MailProvider::of_address(address).map_or_else(
            || MailProvider::guess(address),
            |provider| provider.endpoints(address),
        );
        Self::new(name, address, imap, smtp)
    }

    pub fn validate(&self) -> Result<(), AccountError> {
        self.imap.validate()?;
        self.smtp.validate()
    }

    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            &self.address
        } else {
            &self.name
        }
    }

    fn validate_address(address: &str) -> Result<(), AccountError> {
        let valid = address.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !address.contains(char::is_whitespace)
                && !domain.contains('@')
        });
        valid
            .then_some(())
            .ok_or_else(|| AccountError::InvalidAddress(address.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Security;

    #[test]
    fn refuses_to_send_a_password_in_clear_text_to_a_remote_server() {
        let plain = |host: &str| Endpoint::new(host, 143, Security::Plain, "ann");
        let build = |host: &str| Account::new("Ann", "ann@example.com", plain(host), plain(host));

        assert_eq!(
            build("mail.example.com"),
            Err(AccountError::UnencryptedRemote("mail.example.com".into()))
        );
        assert!(build("127.0.0.1").is_ok());
    }
}
