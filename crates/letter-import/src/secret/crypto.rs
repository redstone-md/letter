//! The ciphers that other mail clients use to protect their saved passwords.
//!
//! Chromium's `os_crypt`, which Electron's `safeStorage` builds on, writes a
//! three-byte version tag (`v10` or `v11`) before the ciphertext. The cipher
//! itself depends on the platform, not on the tag: AES-128-CBC with a fixed
//! all-spaces IV on macOS and Linux, AES-256-GCM on Windows.

use aes::Aes128;
use aes_gcm::{AeadInPlace, Aes256Gcm, KeyInit, Nonce, Tag};
use cbc::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::Hmac;
use secrecy::SecretString;
use sha1::Sha1;

use super::SecretReadError;

/// The 16-byte IV that Chromium uses for every CBC blob: sixteen spaces.
const CBC_IV: [u8; 16] = [b' '; 16];
/// The salt that Chromium derives its CBC key with.
#[cfg_attr(windows, allow(dead_code, reason = "Windows keeps the key itself"))]
const SALT: &[u8] = b"saltysalt";
/// AES-256-GCM prepends a 12-byte nonce and appends a 16-byte tag.
const GCM_NONCE: usize = 12;
const GCM_TAG: usize = 16;

/// A key ready to decrypt one client's blob, already in the form the platform
/// cipher needs.
#[allow(dead_code, reason = "each variant is built on one platform only")]
pub(crate) enum Key {
    /// macOS and Linux: AES-128-CBC.
    Cbc128([u8; 16]),
    /// Windows: AES-256-GCM.
    Gcm256([u8; 32]),
}

impl Key {
    /// Derives the AES-128-CBC key from a keychain password, as Chromium does:
    /// PBKDF2-HMAC-SHA1 over the fixed salt. macOS uses 1003 rounds, Linux 1.
    #[cfg_attr(windows, allow(dead_code, reason = "Windows keeps the key itself"))]
    pub(crate) fn from_password(password: &[u8], rounds: u32) -> Self {
        let mut key = [0u8; 16];
        // The function only fails for a zero-length output, which cannot happen.
        let _ = pbkdf2::pbkdf2::<Hmac<Sha1>>(password, SALT, rounds, &mut key);
        Self::Cbc128(key)
    }
}

/// Decrypts one `os_crypt` blob. The plaintext is wrapped at once so it never
/// lingers in an ordinary string.
pub(crate) fn decrypt(blob: &[u8], key: &Key) -> Result<SecretString, SecretReadError> {
    let body = strip_version(blob);
    let plaintext = match key {
        Key::Cbc128(bytes) => decrypt_cbc(body, bytes)?,
        Key::Gcm256(bytes) => decrypt_gcm(body, bytes)?,
    };
    let text = String::from_utf8(plaintext).map_err(|_| SecretReadError::Format)?;
    Ok(SecretString::from(text))
}

/// Removes the `v10`/`v11` tag when it is there. A blob written with an empty
/// keychain password carries none.
fn strip_version(blob: &[u8]) -> &[u8] {
    match blob {
        [b'v', b'1', b'0' | b'1', rest @ ..] => rest,
        _ => blob,
    }
}

fn decrypt_cbc(body: &[u8], key: &[u8; 16]) -> Result<Vec<u8>, SecretReadError> {
    let mut buffer = body.to_vec();
    cbc::Decryptor::<Aes128>::new(key.into(), &CBC_IV.into())
        .decrypt_padded_mut::<Pkcs7>(&mut buffer)
        .map(<[u8]>::to_vec)
        .map_err(|_| SecretReadError::Format)
}

fn decrypt_gcm(body: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, SecretReadError> {
    if body.len() < GCM_NONCE + GCM_TAG {
        return Err(SecretReadError::Format);
    }
    let (nonce, rest) = body.split_at(GCM_NONCE);
    let (ciphertext, tag) = rest.split_at(rest.len() - GCM_TAG);
    let mut buffer = ciphertext.to_vec();
    Aes256Gcm::new(key.into())
        .decrypt_in_place_detached(
            Nonce::from_slice(nonce),
            &[],
            buffer.as_mut_slice(),
            Tag::from_slice(tag),
        )
        .map_err(|_| SecretReadError::Format)?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use aes_gcm::{AeadInPlace, Aes256Gcm, KeyInit, Nonce};
    use cbc::cipher::{BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
    use secrecy::ExposeSecret;

    use super::*;

    /// Builds a CBC blob the way macOS and Linux store one, then reads it back.
    #[test]
    fn reads_a_cbc_blob_it_made_itself() {
        let key = Key::from_password(b"a made-up keychain secret", 1003);
        let Key::Cbc128(bytes) = key else {
            panic!("expected a CBC key");
        };
        let mut buffer = b"hunter2".to_vec();
        buffer.resize(16, 0);
        let end = cbc::Encryptor::<Aes128>::new(bytes.as_ref().into(), &CBC_IV.into())
            .encrypt_padded_mut::<Pkcs7>(&mut buffer, b"hunter2".len())
            .expect("padded")
            .len();
        let mut blob = b"v10".to_vec();
        blob.extend_from_slice(&buffer[..end]);

        let read = decrypt(&blob, &Key::Cbc128(bytes)).expect("a password");
        assert_eq!(read.expose_secret(), "hunter2");
    }

    /// Builds a GCM blob the way Windows stores one, then reads it back.
    #[test]
    fn reads_a_gcm_blob_it_made_itself() {
        let key = [7u8; 32];
        let nonce = [3u8; GCM_NONCE];
        let mut buffer = b"app-password-1234".to_vec();
        let tag = Aes256Gcm::new(&key.into())
            .encrypt_in_place_detached(Nonce::from_slice(&nonce), &[], buffer.as_mut_slice())
            .expect("sealed");
        let mut blob = b"v10".to_vec();
        blob.extend_from_slice(&nonce);
        blob.extend_from_slice(&buffer);
        blob.extend_from_slice(&tag);

        let read = decrypt(&blob, &Key::Gcm256(key)).expect("a password");
        assert_eq!(read.expose_secret(), "app-password-1234");
    }

    #[test]
    fn a_wrong_key_is_an_error_not_a_panic() {
        let blob = b"v10somenonsensethatisnotrealciphertext".to_vec();
        assert!(decrypt(&blob, &Key::Cbc128([1u8; 16])).is_err());
    }
}
