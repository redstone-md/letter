mod passwords;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use directories::BaseDirs;
use ini::Ini;
use letter_accounts::{Account, Endpoint, Security};
use regex::Regex;
use secrecy::SecretString;
use serde_json::Value;

use self::passwords::SavedLogins;
use crate::{
    importer::{ImportError, ImportedAccounts, MailClientImporter, SkipReason, SkippedAccount},
    secret::{FoundSecrets, SecretReadError},
};

const NAME: &str = "Thunderbird";

static PREFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "the pattern is a constant")]
    Regex::new(r#"(?m)^user_pref\("([^"]+)",\s*(.*)\);\s*$"#).unwrap()
});

/// Values of `socketType` and `try_ssl` in Thunderbird's preferences.
const SOCKET_STARTTLS: &str = "2";
const SOCKET_TLS: &str = "3";
/// The value of `authMethod` for a sign-in on the page of the service.
const AUTH_BROWSER: &str = "10";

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

    /// The folder of the profile in use and its settings.
    fn profile(&self) -> Result<Option<(PathBuf, Preferences)>, ImportError> {
        let Some(root) = &self.root else {
            return Ok(None);
        };
        let Some(profile) = Self::default_profile(root)? else {
            return Ok(None);
        };
        let path = profile.join("prefs.js");
        let text = fs::read_to_string(&path).map_err(|source| ImportError::Io { path, source })?;
        Ok(Some((profile, Preferences::parse(&text))))
    }
}

impl MailClientImporter for ThunderbirdImporter {
    fn name(&self) -> &'static str {
        NAME
    }

    fn import(&self) -> Result<Option<ImportedAccounts>, ImportError> {
        let Some((profile, preferences)) = self.profile()? else {
            return Ok(None);
        };
        let mut imported = preferences.accounts();
        let Some(logins) = SavedLogins::read(&profile) else {
            return Ok(Some(imported));
        };
        let has_password =
            |account: &&Account| !preferences.signs_in_by_browser(account) && logins.know(account);
        let known = imported.accounts.iter().filter(has_password);
        imported.with_password = known.map(|account| account.id.clone()).collect();
        imported.asks_primary = !imported.with_password.is_empty() && logins.ask_primary();
        Ok(Some(imported))
    }

    fn read_secrets(&self, primary: &SecretString) -> Result<FoundSecrets, SecretReadError> {
        let found = self.profile().map_err(|_| SecretReadError::Format)?;
        let mut secrets = FoundSecrets {
            source: NAME,
            ..FoundSecrets::default()
        };
        if let Some((profile, preferences)) = found
            && let Some(logins) = SavedLogins::read(&profile)
        {
            secrets.secrets = logins.open(&preferences.accounts().accounts, primary)?;
        }
        Ok(secrets)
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

    fn keys(&self) -> impl Iterator<Item = &str> {
        let keys = self.get("mail.accountmanager.accounts").unwrap_or_default();
        keys.split(',').filter(|key| !key.is_empty())
    }

    fn server_of(&self, key: &str) -> Option<String> {
        let server = self.get(&format!("mail.account.{key}.server"))?;
        Some(format!("mail.server.{server}"))
    }

    fn accounts(&self) -> ImportedAccounts {
        let mut imported = ImportedAccounts {
            source: NAME,
            ..ImportedAccounts::default()
        };
        for key in self.keys() {
            match self.account(key) {
                Some(Ok(account)) => imported.accounts.push(account),
                Some(Err(skipped)) => imported.skipped.push(skipped),
                None => {}
            }
        }
        imported
    }

    fn signs_in_by_browser(&self, account: &Account) -> bool {
        let servers = self.keys().filter_map(|key| self.server_of(key));
        let mut servers = servers.filter(|server| {
            let is =
                |part: &str, wanted: &str| self.get(&format!("{server}.{part}")) == Some(wanted);
            is("hostname", &account.imap.host) && is("userName", &account.imap.username)
        });
        servers.any(|server| self.get(&format!("{server}.authMethod")) == Some(AUTH_BROWSER))
    }

    /// `None` for entries that are no mailboxes, such as Local Folders.
    fn account(&self, key: &str) -> Option<Result<Account, SkippedAccount>> {
        let server = self.server_of(key)?;
        let kind = self.get(&format!("{server}.type"))?;
        if matches!(kind, "none" | "nntp" | "rss" | "im") {
            return None;
        }
        let identities = self.get(&format!("mail.account.{key}.identities"));
        let identity = identities.and_then(|all| all.split(',').next());
        let identity = format!("mail.identity.{}", identity.unwrap_or_default());
        let address = self.get(&format!("{identity}.useremail"));
        let shown = address.or_else(|| self.get(&format!("{server}.name")));
        let skipped = |reason| Some(Err(SkippedAccount::new(shown.unwrap_or(key), reason)));
        let address = match (kind, address) {
            ("imap", Some(address)) => address,
            ("pop3", _) => return skipped(SkipReason::Pop3),
            _ => return skipped(SkipReason::Unusable),
        };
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
        let account = account.map(|account| Account {
            signature: self
                .get(&format!("{identity}.htmlSigText"))
                .filter(|_| self.get(&format!("{identity}.htmlSigFormat")) != Some("true"))
                .unwrap_or_default()
                .to_owned(),
            ..account
        });
        Some(account.map_err(|error| SkippedAccount::of(address, &error)))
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
