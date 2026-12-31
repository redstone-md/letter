pub use letter_core::AccountId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    credential::SignIn, endpoint::Endpoint, identity::OwnAddress, passwords::SendingPassword,
    provider::MailProvider, stamp::Stamp,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AccountError {
    #[error("\"{0}\" is not an email address")]
    InvalidAddress(String),
    #[error("a server name is required")]
    MissingHost,
    #[error("{0} would receive the password without encryption")]
    UnencryptedRemote(String),
}

/// A mailbox, its servers, and what its owner chose for it.
///
/// Every field added after the first version has a default, so that files
/// written before still load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    pub name: String,
    /// The main address. The others are in `addresses`.
    pub address: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signature: String,
    #[serde(default, skip_serializing_if = "SignIn::is_password")]
    pub sign_in: SignIn,
    pub imap: Endpoint,
    pub smtp: Endpoint,
    #[serde(default, skip_serializing_if = "SendingPassword::is_same")]
    pub sending_password: SendingPassword,
    /// Short name and colour. Blank until the account is saved.
    #[serde(default, skip_serializing_if = "Stamp::is_blank")]
    pub stamp: Stamp,
    /// The owner's other addresses that reach this mailbox. Change them with
    /// `set_address` and `remove_address`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<OwnAddress>,
    /// Proposed addresses that the owner refused, lowercase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declined_addresses: Vec<String>,
    /// Addresses that forward the owner's mail to this mailbox, lowercase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forwarders: Vec<String>,
    /// Names under which the server of this mailbox signs its sender checks,
    /// lowercase, as far as they were learnt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub result_servers: Vec<String>,
    /// The server was found to write no results of sender checks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub writes_no_results: bool,
    /// Its own mail says so, not that of another mailbox on the same server.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub results_are_own: bool,
    /// The owner agreed to check signatures on this computer, which asks the
    /// DNS resolver about senders.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checks_signatures: bool,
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
            sending_password: SendingPassword::Same,
            stamp: Stamp::default(),
            addresses: Vec::new(),
            declined_addresses: Vec::new(),
            forwarders: Vec::new(),
            result_servers: Vec::new(),
            writes_no_results: false,
            results_are_own: false,
            checks_signatures: false,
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

    /// This account, newly signed in, with everything that was chosen and
    /// learnt for `known` before. What was learnt about a server is dropped
    /// when the server changed.
    pub fn with_choices_of(self, known: &Self) -> Self {
        let same_server = self.imap.is_same_server(&known.imap);
        Self {
            signature: known.signature.clone(),
            stamp: known.stamp.clone(),
            addresses: known.addresses.clone(),
            declined_addresses: known.declined_addresses.clone(),
            forwarders: known.forwarders.clone(),
            result_servers: if same_server {
                known.result_servers.clone()
            } else {
                Vec::new()
            },
            writes_no_results: same_server && known.writes_no_results,
            results_are_own: same_server && known.results_are_own,
            checks_signatures: known.checks_signatures,
            ..self
        }
    }

    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            &self.address
        } else {
            &self.name
        }
    }

    fn validate_address(address: &str) -> Result<(), AccountError> {
        is_address(address)
            .then_some(())
            .ok_or_else(|| AccountError::InvalidAddress(address.to_owned()))
    }
}

/// Whether the text has the form of one address.
pub(super) fn is_address(text: &str) -> bool {
    text.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && domain.split('.').all(|label| !label.is_empty())
            && !text.contains(char::is_whitespace)
            // Pasted with its brackets, or two at once: it would match no mail.
            && !text.contains(['<', '>', '(', ')', ',', ';', ':', '"'])
            && !domain.contains('@')
    })
}

/// Puts accounts in the order of `order`; those it does not name come last, as
/// they were.
pub fn arrange(accounts: &mut [Account], order: &[AccountId]) {
    let place = |account: &Account| {
        let place = order.iter().position(|id| *id == account.id);
        place.unwrap_or(order.len())
    };
    accounts.sort_by_key(place);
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
