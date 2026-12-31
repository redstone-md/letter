mod secret;

use std::{fs, io, path::PathBuf};

use directories::BaseDirs;
use letter_accounts::{Account, AccountError, Endpoint, Security};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::Value;

use self::secret::{blob_bytes, secrets_from_keyset};
use crate::{
    importer::{ImportError, ImportedAccounts, MailClientImporter, SkipReason, SkippedAccount},
    secret::{FoundSecrets, SecretReadError, can_open},
};

/// The keychain service and account Mailspring 1.11 and earlier used.
const LEGACY_SERVICE: &str = "Mailspring";
const LEGACY_ACCOUNT: &str = "Mailspring Keys";

const NAME: &str = "Mailspring";

#[derive(Deserialize)]
struct ConfigDocument {
    /// Settings that apply on every platform live under this key.
    #[serde(rename = "*")]
    global: GlobalConfig,
}

#[derive(Deserialize)]
struct GlobalConfig {
    /// Each is read by itself, so that a damaged one keeps only itself back.
    #[serde(default)]
    accounts: Vec<Value>,
    /// The encrypted keyset, since Mailspring 1.12. A JSON-serialised Node
    /// buffer, or a string. Absent in older versions, which used keytar.
    #[serde(default)]
    credentials: Option<Value>,
}

impl GlobalConfig {
    /// Whether a keyset lies where Letter can open it. The older entry of
    /// macOS can only be looked for by asking for it.
    fn has_open_keyset(&self) -> bool {
        match self.credentials.as_ref().and_then(blob_bytes) {
            Some(blob) if !blob.is_empty() => can_open(&blob),
            _ => cfg!(target_os = "macos"),
        }
    }
}

#[derive(Deserialize)]
struct MailspringAccount {
    #[serde(default)]
    name: String,
    #[serde(rename = "emailAddress")]
    address: String,
    /// `gmail` and `office365` signed in on the page of their service, so
    /// there is no password.
    #[serde(default)]
    provider: String,
    settings: ServerSettings,
}

impl MailspringAccount {
    fn has_password(&self) -> bool {
        !matches!(self.provider.as_str(), "gmail" | "office365" | "outlook")
    }
}

#[derive(Deserialize)]
struct ServerSettings {
    imap_host: String,
    imap_port: u16,
    imap_username: String,
    imap_security: String,
    smtp_host: String,
    smtp_port: u16,
    smtp_username: String,
    smtp_security: String,
}

/// Reads Mailspring's `config.json`.
#[derive(Debug, Clone)]
pub struct MailspringImporter {
    config: Option<PathBuf>,
}

impl Default for MailspringImporter {
    fn default() -> Self {
        Self {
            config: BaseDirs::new()
                .map(|dirs| dirs.config_dir().join("Mailspring").join("config.json")),
        }
    }
}

impl MailspringImporter {
    pub fn from_config(path: impl Into<PathBuf>) -> Self {
        Self {
            config: Some(path.into()),
        }
    }

    fn security(label: &str) -> Security {
        match label {
            "SSL / TLS" => Security::Tls,
            "STARTTLS" => Security::StartTls,
            _ => Security::Plain,
        }
    }

    fn convert(source: &MailspringAccount) -> Result<Account, AccountError> {
        let settings = &source.settings;
        Account::new(
            &source.name,
            &source.address,
            Endpoint::new(
                &settings.imap_host,
                settings.imap_port,
                Self::security(&settings.imap_security),
                &settings.imap_username,
            ),
            Endpoint::new(
                &settings.smtp_host,
                settings.smtp_port,
                Self::security(&settings.smtp_security),
                &settings.smtp_username,
            ),
        )
    }
}

impl MailClientImporter for MailspringImporter {
    fn name(&self) -> &'static str {
        NAME
    }

    fn import(&self) -> Result<Option<ImportedAccounts>, ImportError> {
        let Some(path) = &self.config else {
            return Ok(None);
        };
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(ImportError::Io {
                    path: path.clone(),
                    source,
                });
            }
        };
        let document: ConfigDocument =
            serde_json::from_str(&text).map_err(|error| ImportError::Format {
                path: path.clone(),
                reason: error.to_string(),
            })?;
        let mut imported = ImportedAccounts {
            source: NAME,
            ..ImportedAccounts::default()
        };
        let has_keyset = document.global.has_open_keyset();
        for entry in document.global.accounts {
            let name = ["emailAddress", "name", "id"]
                .into_iter()
                .find_map(|key| entry.get(key)?.as_str())
                .unwrap_or(NAME)
                .to_owned();
            let Ok(source) = serde_json::from_value::<MailspringAccount>(entry) else {
                let skipped = SkippedAccount::new(&name, SkipReason::Unusable);
                imported.skipped.push(skipped);
                continue;
            };
            match Self::convert(&source) {
                Ok(account) => {
                    if has_keyset && source.has_password() {
                        imported.with_password.insert(account.id.clone());
                    }
                    imported.accounts.push(account);
                }
                Err(error) => imported.skipped.push(SkippedAccount::of(&name, &error)),
            }
        }
        Ok(Some(imported))
    }

    fn read_secrets(&self, _primary: &SecretString) -> Result<FoundSecrets, SecretReadError> {
        let Some(path) = &self.config else {
            return Ok(FoundSecrets::default());
        };
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(FoundSecrets::default());
            }
            Err(source) => {
                return Err(SecretReadError::Io {
                    path: path.clone(),
                    source,
                });
            }
        };
        let document: ConfigDocument =
            serde_json::from_str(&text).map_err(|_| SecretReadError::Format)?;
        let mut found = FoundSecrets {
            source: NAME,
            ..FoundSecrets::default()
        };
        if let Some(keyset) = self.keyset(document.global.credentials.as_ref(), path)? {
            found.secrets = secrets_from_keyset(keyset.expose_secret());
        }
        Ok(found)
    }
}
