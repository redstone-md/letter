use std::{fmt, str::FromStr};

use thiserror::Error;
use url::{Host, Url};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvalidAddress {
    #[error("{0:?} is not an address")]
    NotAnAddress(String),
    #[error("releases are fetched over https only")]
    NotEncrypted,
    #[error("the address holds a password, a question or a fragment")]
    TooMuch,
}

/// The folder on the internet in which the description and the files lie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAddress(Url);

impl UpdateAddress {
    /// Whom the user is asked about: "Ask example.com once a day?"
    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }

    /// Everything lies in one folder, so a description cannot name a server.
    pub(super) fn file(&self, name: &str) -> Result<Url, InvalidAddress> {
        self.0
            .join(name)
            .map_err(|_| InvalidAddress::NotAnAddress(name.to_owned()))
    }

    pub(super) fn is_local(&self) -> bool {
        is_loopback(&self.0)
    }
}

/// Whether nothing between here and there can read or change what is sent.
pub(super) fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}

impl FromStr for UpdateAddress {
    type Err = InvalidAddress;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut url = Url::parse(text.trim())
            .ok()
            .filter(|url| url.has_host())
            .ok_or_else(|| InvalidAddress::NotAnAddress(text.to_owned()))?;
        let is_private = url.scheme() == "https" || url.scheme() == "http" && is_loopback(&url);
        if !is_private {
            return Err(InvalidAddress::NotEncrypted);
        }
        let has_more = !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some();
        if has_more {
            return Err(InvalidAddress::TooMuch);
        }
        if !url.path().ends_with('/') {
            url.set_path(&format!("{}/", url.path()));
        }
        Ok(Self(url))
    }
}

impl fmt::Display for UpdateAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
