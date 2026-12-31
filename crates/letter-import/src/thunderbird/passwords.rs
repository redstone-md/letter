//! Thunderbird's `logins.json`. Its servers stand there as plain text, names
//! and passwords are sealed with a key of `key4.db`.

use std::{fs, path::Path};

use letter_accounts::{Account, Endpoint};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;

use crate::secret::{ImportedSecret, KeyDatabase, SecretReadError};

#[derive(Deserialize)]
struct LoginsDocument {
    #[serde(default)]
    logins: Vec<Login>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Login {
    /// `imap://imap.example.com`
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    encrypted_username: String,
    #[serde(default)]
    encrypted_password: String,
}

/// What a profile has saved, still sealed.
pub(super) struct SavedLogins {
    logins: Vec<Login>,
    keys: Result<KeyDatabase, SecretReadError>,
}

fn no_password() -> SecretString {
    SecretString::from("")
}

impl SavedLogins {
    /// `None` when nothing was ever saved.
    pub fn read(profile: &Path) -> Option<Self> {
        let text = fs::read_to_string(profile.join("logins.json")).ok()?;
        let document: LoginsDocument = serde_json::from_str(&text).ok()?;
        Some(Self {
            logins: document.logins,
            keys: KeyDatabase::read(&profile.join("key4.db")),
        })
    }

    fn of_server<'a>(
        &'a self,
        kind: &str,
        server: &Endpoint,
    ) -> impl Iterator<Item = &'a Login> + use<'a> {
        let name = format!("{kind}://{}", server.host);
        let logins = self.logins.iter();
        logins.filter(move |login| login.hostname.eq_ignore_ascii_case(&name))
    }

    /// Whether something is saved for the server of an account. For whom only
    /// the key tells.
    pub fn know(&self, account: &Account) -> bool {
        self.keys.is_ok() && self.of_server("imap", &account.imap).next().is_some()
    }

    /// Whether the user chose a primary password. Most did not.
    pub fn ask_primary(&self) -> bool {
        let keys = self.keys.as_ref();
        keys.is_ok_and(|keys| !keys.takes(&no_password()))
    }

    pub fn open(
        self,
        accounts: &[Account],
        primary: &SecretString,
    ) -> Result<Vec<ImportedSecret>, SecretReadError> {
        if self.logins.is_empty() {
            return Ok(Vec::new());
        }
        let is_sealed = self.ask_primary();
        let database = self.keys.as_ref();
        let keys = match database {
            Ok(database) if is_sealed => database.open(primary)?,
            Ok(database) => database.open(&no_password())?,
            Err(_) => return self.keys.map(|_| Vec::new()),
        };
        let password = |kind: &str, server: &Endpoint| {
            let mut logins = self.of_server(kind, server);
            let login = logins.find(|login| {
                let name = keys.decrypt(&login.encrypted_username);
                name.is_some_and(|name| name.expose_secret() == server.username)
            })?;
            keys.decrypt(&login.encrypted_password)
        };
        let secrets = accounts.iter().map(|account| ImportedSecret {
            account: account.id.clone(),
            imap: password("imap", &account.imap),
            smtp: password("smtp", &account.smtp),
        });
        Ok(secrets.collect())
    }
}
