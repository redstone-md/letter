//! Reading the saved passwords of other mail clients.
//!
//! This is only done after the user explicitly asks to import with passwords.
//! Nothing here reads a secret during the scan, nothing logs one, and the
//! files of the other program are only read, never changed.

mod crypto;
mod keystore;
mod nss;

use std::{io, path::PathBuf};

use letter_accounts::{Account, AccountId, Passwords};
use secrecy::SecretString;
use thiserror::Error;

pub(crate) use crypto::{Key, decrypt};
pub(crate) use keystore::{ChromiumApp, can_open, legacy_keytar_keyset, platform_key};
pub(crate) use nss::KeyDatabase;

/// Why the passwords of a client could not be read. It never carries a secret.
#[derive(Debug, Error)]
pub enum SecretReadError {
    #[error("cannot read {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the saved passwords have an unexpected format")]
    Format,
    #[error("the primary password of the other program is another one")]
    PrimaryPassword,
    #[error("the system keychain is unavailable: {0}")]
    Unavailable(String),
    /// This platform keeps the passwords where Letter may not read them.
    #[error("passwords cannot be read on this system: {0}")]
    Unsupported(String),
}

/// The passwords of one account, as another client stored them. Either server
/// may have its own, or share one.
pub struct ImportedSecret {
    pub account: AccountId,
    pub imap: Option<SecretString>,
    pub smtp: Option<SecretString>,
}

impl ImportedSecret {
    /// The passwords for the servers they were saved for. One that is missing
    /// is taken from the other server only when both belong to one company.
    fn for_servers_of(&self, account: &Account) -> Option<Passwords> {
        let is_one_company = company(&account.imap.host) == company(&account.smtp.host);
        match (self.imap.clone(), self.smtp.clone()) {
            (Some(imap), Some(smtp)) => Some(Passwords::different(imap, smtp)),
            (Some(only), None) | (None, Some(only)) if is_one_company => {
                Some(Passwords::same(only))
            }
            (Some(imap), None) => Some(Passwords::only_receiving(imap)),
            (None, _) => None,
        }
    }
}

/// The passwords read from one client. A mailbox missing from `secrets`, or
/// with neither password, simply keeps its field open for the user to type.
#[derive(Default)]
pub struct FoundSecrets {
    pub source: &'static str,
    pub secrets: Vec<ImportedSecret>,
}

impl FoundSecrets {
    /// The passwords of an account, if they were read.
    pub fn passwords_for(&self, account: &Account) -> Option<Passwords> {
        let mut secrets = self.secrets.iter();
        secrets
            .find(|secret| secret.account == account.id)?
            .for_servers_of(account)
    }
}

/// `example.com` for `imap.example.com`. An address stands for itself.
fn company(host: &str) -> String {
    let host = host.to_lowercase();
    let is_number = host.parse::<std::net::IpAddr>().is_ok();
    let domain = psl::domain_str(&host).filter(|_| !is_number);
    domain.map_or_else(|| host.clone(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use letter_accounts::{Endpoint, Security, SendingPassword};
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn no_company_gets_the_password_of_another() {
        let account = |smtp: &str| {
            let server = |host: &str| Endpoint::new(host, 993, Security::Tls, "ann");
            let address = "ann@example.com";
            Account::new("", address, server("imap.example.com"), server(smtp)).expect("an account")
        };
        let own = account("smtp.example.com");
        let relay = account("smtp.relay.example");
        let cases = [
            (Some("a"), Some("b"), &own, Some(("a", Some("b")))),
            (Some("a"), Some("a"), &relay, Some(("a", Some("a")))),
            (Some("a"), None, &own, Some(("a", Some("a")))),
            (Some("a"), None, &relay, Some(("a", None))),
            (None, Some("b"), &own, Some(("b", Some("b")))),
            (None, Some("b"), &relay, None),
        ];
        for (imap, smtp, account, wanted) in cases {
            let secret = ImportedSecret {
                account: account.id.clone(),
                imap: imap.map(Into::into),
                smtp: smtp.map(Into::into),
            };
            let given = secret.for_servers_of(account);
            let given = given.as_ref().map(|it| {
                let sending = it.sending().map(ExposeSecret::expose_secret);
                (it.receiving.expose_secret(), sending)
            });
            assert_eq!(given, wanted, "{imap:?} {smtp:?}");
        }
        let unknown = Passwords::only_receiving("a".into());
        assert_eq!(unknown.kind(), SendingPassword::Unknown);
    }
}
