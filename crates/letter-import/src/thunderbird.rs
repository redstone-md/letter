use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use directories::BaseDirs;
use ini::Ini;
use letter_accounts::{Account, AccountError, Endpoint, Security};
use regex::Regex;
use serde_json::Value;

use crate::importer::{ImportError, ImportedAccounts, MailClientImporter};

const NAME: &str = "Thunderbird";

static PREFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "the pattern is a constant")]
    Regex::new(r#"(?m)^user_pref\("([^"]+)",\s*(.*)\);\s*$"#).unwrap()
});

/// Values of `socketType` and `try_ssl` in Thunderbird's preferences.
const SOCKET_STARTTLS: &str = "2";
const SOCKET_TLS: &str = "3";

/// Reads the accounts of Thunderbird's default profile from `prefs.js`.
#[derive(Debug, Clone)]
pub struct ThunderbirdImporter {
    root: Option<PathBuf>,
}

impl Default for ThunderbirdImporter {
    fn default() -> Self {
        let root = BaseDirs::new().map(|dirs| {
            if cfg!(target_os = "macos") {
                dirs.data_dir().join("Thunderbird")
            } else if cfg!(target_os = "windows") {
                dirs.config_dir().join("Thunderbird")
            } else {
                dirs.home_dir().join(".thunderbird")
            }
        });
        Self { root }
    }
}

impl ThunderbirdImporter {
    /// `root` is the directory that holds `profiles.ini`.
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        Self {
            root: Some(root.into()),
        }
    }

    /// An `[Install…]` section names the profile in use; older versions mark
    /// it with `Default=1` instead.
    fn default_profile(root: &Path) -> Result<Option<PathBuf>, ImportError> {
        let path = root.join("profiles.ini");
        if !path.exists() {
            return Ok(None);
        }
        let ini = Ini::load_from_file_noescape(&path).map_err(|error| ImportError::Format {
            path,
            reason: error.to_string(),
        })?;
        let installed = ini
            .iter()
            .filter(|(section, _)| section.is_some_and(|name| name.starts_with("Install")))
            .find_map(|(_, values)| values.get("Default"));
        let profiles = || {
            ini.iter()
                .filter(|(section, _)| section.is_some_and(|name| name.starts_with("Profile")))
        };
        let marked = profiles().find(|(_, values)| values.get("Default") == Some("1"));
        let chosen = installed
            .or_else(|| marked.and_then(|(_, values)| values.get("Path")))
            .or_else(|| profiles().find_map(|(_, values)| values.get("Path")));
        // `join` keeps an absolute path as it is.
        Ok(chosen.map(|profile| root.join(profile)))
    }
}

impl MailClientImporter for ThunderbirdImporter {
    fn name(&self) -> &'static str {
        NAME
    }

    fn import(&self) -> Result<Option<ImportedAccounts>, ImportError> {
        let Some(root) = &self.root else {
            return Ok(None);
        };
        let Some(profile) = Self::default_profile(root)? else {
            return Ok(None);
        };
        let path = profile.join("prefs.js");
        let text = fs::read_to_string(&path).map_err(|source| ImportError::Io { path, source })?;
        Ok(Some(Preferences::parse(&text).accounts()))
    }
}

/// The flat key-value store of a Thunderbird profile.
struct Preferences(HashMap<String, String>);

impl Preferences {
    fn parse(text: &str) -> Self {
        let values = PREFERENCE
            .captures_iter(text)
            .filter_map(|captures| {
                let value = match serde_json::from_str::<Value>(&captures[2]).ok()? {
                    Value::String(text) => text,
                    other => other.to_string(),
                };
                Some((captures[1].to_owned(), value))
            })
            .collect();
        Self(values)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    fn accounts(&self) -> ImportedAccounts {
        let mut imported = ImportedAccounts {
            source: NAME,
            ..ImportedAccounts::default()
        };
        let keys = self.get("mail.accountmanager.accounts").unwrap_or_default();
        for key in keys.split(',').filter(|key| !key.is_empty()) {
            match self.account(key) {
                Some(Ok(account)) => imported.accounts.push(account),
                Some(Err(error)) => imported.skipped.push(format!("{key}: {error}")),
                None => {}
            }
        }
        imported
    }

    /// `None` for entries that are not IMAP accounts, such as Local Folders.
    fn account(&self, key: &str) -> Option<Result<Account, AccountError>> {
        let server = self.get(&format!("mail.account.{key}.server"))?;
        let server = format!("mail.server.{server}");
        if self.get(&format!("{server}.type")) != Some("imap") {
            return None;
        }
        let identities = self.get(&format!("mail.account.{key}.identities"))?;
        let identity = format!("mail.identity.{}", identities.split(',').next()?);
        let address = self.get(&format!("{identity}.useremail"))?;
        let smtp = self
            .get(&format!("{identity}.smtpServer"))
            .or_else(|| self.get("mail.smtp.defaultserver"))
            .map(|name| format!("mail.smtpserver.{name}"))
            .unwrap_or_default();

        let account = Account::new(
            self.get(&format!("{identity}.fullName"))
                .unwrap_or_default(),
            address,
            self.endpoint(&server, "userName", "socketType", (993, 143), address),
            self.endpoint(&smtp, "username", "try_ssl", (465, 587), address),
        );
        Some(account.map(|account| {
            Account {
                signature: self
                    .get(&format!("{identity}.htmlSigText"))
                    .filter(|_| self.get(&format!("{identity}.htmlSigFormat")) != Some("true"))
                    .unwrap_or_default()
                    .to_owned(),
                ..account
            }
        }))
    }

    /// `ports` are the defaults with and without implicit TLS: Thunderbird
    /// leaves out a port that equals its default.
    fn endpoint(
        &self,
        prefix: &str,
        username_key: &str,
        security_key: &str,
        ports: (u16, u16),
        address: &str,
    ) -> Endpoint {
        let security = match self.get(&format!("{prefix}.{security_key}")) {
            Some(SOCKET_TLS) => Security::Tls,
            Some(SOCKET_STARTTLS) => Security::StartTls,
            _ => Security::Plain,
        };
        let default_port = if security == Security::Tls {
            ports.0
        } else {
            ports.1
        };
        Endpoint::new(
            self.get(&format!("{prefix}.hostname")).unwrap_or_default(),
            self.get(&format!("{prefix}.port"))
                .and_then(|port| port.parse().ok())
                .unwrap_or(default_port),
            security,
            self.get(&format!("{prefix}.{username_key}"))
                .unwrap_or(address),
        )
    }
}
