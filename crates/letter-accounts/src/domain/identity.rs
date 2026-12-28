//! *My addresses*: under which addresses a mailbox reaches its owner.

use letter_core::{AddressPattern, is_public_provider};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    account::{Account, is_address},
    provider::MailProvider,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum IdentityError {
    #[error("\"{0}\" is neither an address nor *@domain")]
    InvalidPattern(String),
    /// `*@gmail.com` would make every Gmail user the owner.
    #[error("the domain {0} belongs to a mail service, not to one person")]
    SharedDomain(String),
    #[error("{0} is the main address of the account already")]
    MainAddress(String),
}

/// An address of the owner besides the main one of the account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnAddress {
    pub pattern: AddressPattern,
    /// Shown to recipients. Empty: the name of the account.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// `None`: the signature of the account. An empty one is a decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

impl OwnAddress {
    /// Reads what the user typed: `sales@firm.example` or `*@firm.example`.
    pub fn new(text: &str) -> Result<Self, IdentityError> {
        let pattern = AddressPattern::from(text.to_owned());
        let sample = match &pattern {
            AddressPattern::Exact(address) => address.clone(),
            AddressPattern::Domain(domain) => format!("any@{domain}"),
        };
        if !is_address(&sample) || sample.contains('*') {
            return Err(IdentityError::InvalidPattern(text.trim().to_owned()));
        }
        match pattern {
            AddressPattern::Domain(domain)
                if is_public_provider(&domain) || MailProvider::of_address(&sample).is_some() =>
            {
                Err(IdentityError::SharedDomain(domain))
            }
            pattern => Ok(Self {
                pattern,
                name: String::new(),
                signature: None,
            }),
        }
    }
}

/// How the owner appears when writing from one address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// Lowercase, except for the main address, which stays as it was typed.
    pub email: String,
    pub name: String,
    pub signature: String,
}

impl Account {
    /// *My addresses* of this account, the main one first.
    pub fn own_addresses(&self) -> Vec<AddressPattern> {
        let main = AddressPattern::from(self.address.clone());
        std::iter::once(main)
            .chain(self.addresses.iter().map(|own| own.pattern.clone()))
            .collect()
    }

    pub fn is_own(&self, email: &str) -> bool {
        self.is_main(email) || self.addresses.iter().any(|own| own.pattern.matches(email))
    }

    /// The identity of the main address.
    pub fn main_identity(&self) -> Identity {
        Identity {
            email: self.address.clone(),
            name: self.name.clone(),
            signature: self.signature.clone(),
        }
    }

    /// The identity behind one address, or `None` when it is not the owner's.
    /// A single address wins over `*@domain`.
    pub fn identity_of(&self, email: &str) -> Option<Identity> {
        if self.is_main(email) {
            return Some(self.main_identity());
        }
        let matching = || {
            self.addresses
                .iter()
                .filter(|own| own.pattern.matches(email))
        };
        let own = matching()
            .find(|own| matches!(own.pattern, AddressPattern::Exact(_)))
            .or_else(|| matching().next())?;
        Some(Identity {
            email: email.trim().to_lowercase(),
            name: if own.name.is_empty() {
                self.name.clone()
            } else {
                own.name.clone()
            },
            signature: own
                .signature
                .clone()
                .unwrap_or_else(|| self.signature.clone()),
        })
    }

    /// Adds an address, or replaces the entry with the same pattern.
    pub fn set_address(&mut self, address: OwnAddress) -> Result<(), IdentityError> {
        if let AddressPattern::Exact(email) = &address.pattern {
            if self.is_main(email) {
                return Err(IdentityError::MainAddress(email.clone()));
            }
            self.declined_addresses.retain(|declined| declined != email);
        }
        match self
            .addresses
            .iter_mut()
            .find(|own| own.pattern == address.pattern)
        {
            Some(own) => *own = address,
            None => self.addresses.push(address),
        }
        Ok(())
    }

    pub fn remove_address(&mut self, pattern: &AddressPattern) {
        self.addresses.retain(|own| &own.pattern != pattern);
    }

    /// The owner said that a proposed address is not theirs. It is not
    /// proposed again.
    pub fn decline_address(&mut self, email: &str) {
        insert_once(&mut self.declined_addresses, email.trim().to_lowercase());
    }

    /// Marks an address that forwards the owner's mail to this mailbox.
    pub fn add_forwarder(&mut self, email: &str) -> Result<(), IdentityError> {
        let email = email.trim().to_lowercase();
        if !is_address(&email) {
            return Err(IdentityError::InvalidPattern(email));
        }
        insert_once(&mut self.forwarders, email);
        Ok(())
    }

    pub fn remove_forwarder(&mut self, email: &str) {
        self.forwarders
            .retain(|known| !known.eq_ignore_ascii_case(email.trim()));
    }

    fn is_main(&self, email: &str) -> bool {
        AddressPattern::from(self.address.clone()).matches(email)
    }
}

fn insert_once(list: &mut Vec<String>, value: String) {
    if !list.contains(&value) {
        list.push(value);
    }
}
