mod secret;

use std::{fs, io, path::PathBuf};

use directories::BaseDirs;
use letter_accounts::{Account, AccountError, Endpoint, Security};
use secrecy::ExposeSecret;
use serde::Deserialize;

use self::secret::secrets_from_keyset;
use crate::{
    importer::{ImportError, ImportedAccounts, MailClientImporter},
    secret::{FoundSecrets, SecretReadError},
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
    #[serde(default)]
    accounts: Vec<MailspringAccount>,
    /// The encrypted keyset, since Mailspring 1.12. A JSON-serialised Node
    /// buffer, or a string. Absent in older versions, which used keytar.
    #[serde(default)]
    credentials: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct MailspringAccount {
    #[serde(default)]
    name: String,
    #[serde(rename = "emailAddress")]
    address: String,
    settings: ServerSettings,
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
        for account in &document.global.accounts {
            match Self::convert(account) {
                Ok(account) => imported.accounts.push(account),
                Err(error) => imported
                    .skipped
                    .push(format!("{}: {error}", account.address)),
            }
        }
        Ok(Some(imported))
    }

    fn gives_passwords(&self) -> bool {
        true
    }

    fn read_secrets(&self) -> Result<FoundSecrets, SecretReadError> {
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
        if let Some(keyset) = self.keyset(&document, path)? {
            found.secrets = secrets_from_keyset(keyset.expose_secret());
        }
        Ok(found)
    }
}
