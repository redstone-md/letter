//! Where each platform keeps the key that unlocks a Chromium/Electron app's
//! saved passwords, and the older keytar entry some versions used.
//!
//! macOS derives an AES-128 key from a keychain password; Linux uses a
//! hard-coded fallback key when the desktop keyring is not reachable; Windows
//! protects a 32-byte AES-256 key with DPAPI and stores it in `Local State`.

use std::path::PathBuf;

use super::{Key, SecretReadError};

/// A Chromium-based app, named by where it keeps its key.
#[allow(dead_code, reason = "each platform reads a different subset of these")]
pub(crate) struct ChromiumApp<'a> {
    /// macOS keychain service, e.g. `"Mailspring Safe Storage"`.
    pub keychain_service: &'a str,
    /// macOS keychain account, e.g. `"Mailspring"`.
    pub keychain_account: &'a str,
    /// Windows `Local State` file that holds the DPAPI-wrapped key.
    pub local_state: PathBuf,
}

/// The key that decrypts this app's blobs on this platform.
#[cfg(target_os = "macos")]
pub(crate) fn platform_key(app: &ChromiumApp) -> Result<Key, SecretReadError> {
    let entry = keyring::v1::Entry::new(app.keychain_service, app.keychain_account)
        .map_err(|error| SecretReadError::Unavailable(error.to_string()))?;
    let password = match entry.get_password() {
        Ok(password) => password,
        Err(keyring::v1::Error::NoEntry) => {
            return Err(SecretReadError::Unsupported(
                "no Safe Storage key in the keychain".to_owned(),
            ));
        }
        Err(error) => return Err(SecretReadError::Unavailable(error.to_string())),
    };
    // macOS derives the key with 1003 rounds.
    Ok(Key::from_password(password.as_bytes(), 1003))
}

/// Linux stores the real key in the desktop keyring under attributes that the
/// `keyring` crate does not match, so Letter can only read blobs written with
/// Chromium's hard-coded fallback key (`v10`, one PBKDF2 round over "peanuts").
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn platform_key(_app: &ChromiumApp) -> Result<Key, SecretReadError> {
    Ok(Key::from_password(b"peanuts", 1))
}

/// Whether the key of a blob can be had here. The tag in front of it says so
/// and is no secret.
pub(crate) fn can_open(blob: &[u8]) -> bool {
    let needs_keyring = cfg!(all(unix, not(target_os = "macos"))) && !blob.starts_with(b"v10");
    !blob.is_empty() && !needs_keyring
}

#[cfg(windows)]
pub(crate) fn platform_key(app: &ChromiumApp) -> Result<Key, SecretReadError> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use windows_dpapi::{Scope, decrypt_data};

    const DPAPI_PREFIX: &[u8] = b"DPAPI";

    let text = match std::fs::read_to_string(&app.local_state) {
        Ok(text) => text,
        Err(source) => {
            return Err(SecretReadError::Io {
                path: app.local_state.clone(),
                source,
            });
        }
    };
    let document: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| SecretReadError::Format)?;
    let encoded = document
        .get("os_crypt")
        .and_then(|crypt| crypt.get("encrypted_key"))
        .and_then(serde_json::Value::as_str)
        .ok_or(SecretReadError::Format)?;
    let wrapped = STANDARD
        .decode(encoded)
        .map_err(|_| SecretReadError::Format)?;
    let wrapped = wrapped
        .strip_prefix(DPAPI_PREFIX)
        .ok_or(SecretReadError::Format)?;
    let key = decrypt_data(wrapped, Scope::User, None)
        .map_err(|error| SecretReadError::Unavailable(error.to_string()))?;
    let key: [u8; 32] = key.try_into().map_err(|_| SecretReadError::Format)?;
    Ok(Key::Gcm256(key))
}

/// The plaintext keyset that Mailspring 1.11 and earlier stored through keytar,
/// if it is still there. Only macOS names such an entry in the way of the
/// `keyring` crate.
#[cfg(target_os = "macos")]
pub(crate) fn legacy_keytar_keyset(
    service: &str,
    account: &str,
) -> Result<Option<String>, SecretReadError> {
    let entry = keyring::v1::Entry::new(service, account)
        .map_err(|error| SecretReadError::Unavailable(error.to_string()))?;
    match entry.get_password() {
        Ok(keyset) => Ok(Some(keyset)),
        Err(keyring::v1::Error::NoEntry) => Ok(None),
        Err(error) => Err(SecretReadError::Unavailable(error.to_string())),
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn legacy_keytar_keyset(
    _service: &str,
    _account: &str,
) -> Result<Option<String>, SecretReadError> {
    Ok(None)
}
