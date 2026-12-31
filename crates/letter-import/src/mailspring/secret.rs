//! Reading Mailspring's saved passwords. Only reached after the user asks to
//! import with passwords; nothing here runs during the scan.

use std::{collections::HashMap, path::Path};

use letter_accounts::AccountId;
use secrecy::SecretString;
use serde_json::Value;

use super::{LEGACY_ACCOUNT, LEGACY_SERVICE, MailspringImporter};
use crate::secret::{
    ChromiumApp, ImportedSecret, SecretReadError, can_open, decrypt, legacy_keytar_keyset,
    platform_key,
};

impl MailspringImporter {
    /// The decrypted keyset, or `None` when nothing is stored. Tries the
    /// current `safeStorage` blob first, then the older keytar entry.
    pub(super) fn keyset(
        &self,
        credentials: Option<&Value>,
        path: &Path,
    ) -> Result<Option<SecretString>, SecretReadError> {
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        let app = ChromiumApp {
            keychain_service: "Mailspring Safe Storage",
            keychain_account: "Mailspring",
            local_state: directory.join("Local State"),
        };
        if let Some(credentials) = credentials {
            let blob = blob_bytes(credentials).ok_or(SecretReadError::Format)?;
            if !blob.is_empty() && !can_open(&blob) {
                return Err(SecretReadError::Unsupported(
                    "their key lies in the keyring of the desktop".to_owned(),
                ));
            }
            if !blob.is_empty() {
                let decrypted = platform_key(&app).and_then(|key| decrypt(&blob, &key));
                return match decrypted {
                    Ok(keyset) => Ok(Some(keyset)),
                    // A machine that moved from keytar may still carry it.
                    Err(primary) => match legacy_keyset()? {
                        Some(keyset) => Ok(Some(keyset)),
                        None => Err(primary),
                    },
                };
            }
        }
        legacy_keyset()
    }
}

/// The keyset from the keychain entry older Mailspring versions used.
fn legacy_keyset() -> Result<Option<SecretString>, SecretReadError> {
    Ok(legacy_keytar_keyset(LEGACY_SERVICE, LEGACY_ACCOUNT)?.map(SecretString::from))
}

/// Turns the keyset JSON into one secret per account. Mailspring names its
/// entries `<address>-imap` and `<address>-smtp`; its OAuth refresh tokens
/// belong to Mailspring's own client and are left behind.
pub(super) fn secrets_from_keyset(keyset: &str) -> Vec<ImportedSecret> {
    let entries: HashMap<String, Value> = serde_json::from_str(keyset).unwrap_or_default();
    let mut by_address: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    for (key, value) in &entries {
        let Some(password) = value.as_str().filter(|text| !text.is_empty()) else {
            continue;
        };
        if let Some(address) = key.strip_suffix("-imap") {
            by_address.entry(address.to_owned()).or_default().0 = Some(password.to_owned());
        } else if let Some(address) = key.strip_suffix("-smtp") {
            by_address.entry(address.to_owned()).or_default().1 = Some(password.to_owned());
        }
    }
    by_address
        .into_iter()
        .map(|(address, (imap, smtp))| ImportedSecret {
            account: AccountId::from_address(&address),
            imap: imap.map(SecretString::from),
            smtp: smtp.map(SecretString::from),
        })
        .collect()
}

/// The raw bytes of the stored `credentials`, whichever way they were written:
/// a JSON-serialised Node buffer (`{"type":"Buffer","data":[…]}`), a bare byte
/// array, or a string.
pub(super) fn blob_bytes(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::String(text) => Some(text.clone().into_bytes()),
        Value::Array(items) => bytes_from(items),
        Value::Object(map) => map
            .get("data")
            .and_then(Value::as_array)
            .and_then(|items| bytes_from(items)),
        _ => None,
    }
}

fn bytes_from(items: &[Value]) -> Option<Vec<u8>> {
    items
        .iter()
        .map(|item| item.as_u64().and_then(|byte| u8::try_from(byte).ok()))
        .collect()
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn maps_imap_and_smtp_and_ignores_oauth_tokens() {
        let keyset = r#"{
            "ann@example.com-imap": "imap-pw",
            "ann@example.com-smtp": "smtp-pw",
            "ann@example.com-refresh-token": "a-mailspring-token",
            "ann@example.com-dav": "",
            "cora@example.net-imap": "only-imap"
        }"#;
        let mut secrets = secrets_from_keyset(keyset);
        secrets.sort_by_key(|secret| secret.account.to_string());

        assert_eq!(secrets.len(), 2);
        let ann = &secrets[0];
        assert_eq!(ann.account, AccountId::from_address("ann@example.com"));
        assert_eq!(
            ann.imap.as_ref().map(ExposeSecret::expose_secret),
            Some("imap-pw")
        );
        assert_eq!(
            ann.smtp.as_ref().map(ExposeSecret::expose_secret),
            Some("smtp-pw")
        );
        // The refresh token is Mailspring's own; it is never taken.
        let cora = &secrets[1];
        assert_eq!(
            cora.imap.as_ref().map(ExposeSecret::expose_secret),
            Some("only-imap")
        );
    }

    #[test]
    fn reads_bytes_from_either_json_shape() {
        let object = serde_json::json!({"type": "Buffer", "data": [1, 2, 255]});
        assert_eq!(blob_bytes(&object), Some(vec![1, 2, 255]));
        let array = serde_json::json!([7, 8]);
        assert_eq!(blob_bytes(&array), Some(vec![7, 8]));
        let string = serde_json::json!("v10");
        assert_eq!(blob_bytes(&string), Some(b"v10".to_vec()));
        // A byte out of range is rejected rather than truncated.
        assert_eq!(blob_bytes(&serde_json::json!([999])), None);
    }
}
