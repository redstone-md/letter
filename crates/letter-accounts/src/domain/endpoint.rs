use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use super::account::AccountError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Security {
    #[default]
    Tls,
    StartTls,
    /// Accepted for loopback servers only, such as a local mail bridge.
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub security: Security,
    pub username: String,
}

impl Endpoint {
    pub fn new(host: &str, port: u16, security: Security, username: &str) -> Self {
        Self {
            host: host.trim().to_owned(),
            port,
            security,
            username: username.trim().to_owned(),
        }
    }

    /// Bridges of several providers may all listen on this computer, each on a
    /// port of its own.
    pub fn is_same_server(&self, other: &Self) -> bool {
        self.port == other.port && self.host.eq_ignore_ascii_case(&other.host)
    }

    pub(super) fn validate(&self) -> Result<(), AccountError> {
        if self.host.is_empty() {
            return Err(AccountError::MissingHost);
        }
        if self.security == Security::Plain && !self.is_loopback() {
            return Err(AccountError::UnencryptedRemote(self.host.clone()));
        }
        Ok(())
    }

    fn is_loopback(&self) -> bool {
        self.host.eq_ignore_ascii_case("localhost")
            || self
                .host
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    }
}
