//! The key database of NSS (`key4.db`), which Thunderbird keeps beside its
//! passwords.
//!
//! The database holds keys that are sealed with the primary password, which is
//! empty for most people. Each password names the key that it is sealed with.

use std::path::Path;

use aes::Aes256;
use asn1_rs::{Any, FromDer, Oid, oid};
use base64::{Engine, engine::general_purpose::STANDARD};
use cbc::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use des::TdesEde3;
use hmac::{Hmac, Mac};
use rusqlite::{Connection, OpenFlags};
use secrecy::{ExposeSecret, SecretBox, SecretString, zeroize::Zeroizing};
use sha1::{Digest, Sha1};
use sha2_for_pbkdf2::Sha256;

use super::SecretReadError;

const PBE_SHA1_TRIPLE_DES: Oid = oid!(1.2.840.113549.1.12.5.1.3);
const PBES2: Oid = oid!(1.2.840.113549.1.5.13);
const TRIPLE_DES_CBC: Oid = oid!(1.2.840.113549.3.7);
const AES_256_CBC: Oid = oid!(2.16.840.1.101.3.4.1.42);

/// What opens under the right primary password.
const CHECK: &[u8] = b"password-check";
/// NSS uses 10,000. More comes from a damaged file.
const MOST_ROUNDS: u32 = 5_000_000;

type Bytes = Zeroizing<Vec<u8>>;

/// A `key4.db` that was read into memory.
pub(crate) struct KeyDatabase {
    salt: Vec<u8>,
    check: Vec<u8>,
    /// The name of each key and the sealed key.
    keys: Vec<(Vec<u8>, Vec<u8>)>,
}

/// The keys of a database, opened with its primary password.
pub(crate) struct OpenKeys(Vec<(Vec<u8>, SecretBox<Vec<u8>>)>);

impl KeyDatabase {
    pub(crate) fn read(path: &Path) -> Result<Self, SecretReadError> {
        let unreadable = |error: rusqlite::Error| SecretReadError::Unavailable(error.to_string());
        let database = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(unreadable)?;
        let (salt, check) = database
            .query_row(
                "SELECT item1, item2 FROM metaData WHERE id = 'password'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(unreadable)?;
        let mut rows = database
            .prepare("SELECT a102, a11 FROM nssPrivate WHERE a102 NOT NULL AND a11 NOT NULL")
            .map_err(unreadable)?;
        let keys = rows
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(Iterator::collect)
            .map_err(unreadable)?;
        Ok(Self { salt, check, keys })
    }

    /// Whether this is the primary password. Nothing else is opened.
    pub(crate) fn takes(&self, primary: &SecretString) -> bool {
        self.unseal(&self.check, primary)
            .is_some_and(|text| text.starts_with(CHECK))
    }

    pub(crate) fn open(&self, primary: &SecretString) -> Result<OpenKeys, SecretReadError> {
        if !self.takes(primary) {
            return Err(SecretReadError::PrimaryPassword);
        }
        let keys = self.keys.iter();
        let keys = keys.filter_map(|(name, sealed)| {
            let mut key = self.unseal(sealed, primary)?;
            Some((
                name.clone(),
                SecretBox::new(Box::new(std::mem::take(&mut *key))),
            ))
        });
        Ok(OpenKeys(keys.collect()))
    }

    /// `None` for a wrong password and for a damaged entry.
    fn unseal(&self, sealed: &[u8], primary: &SecretString) -> Option<Bytes> {
        let [algorithm, text] = parts(&whole(sealed)?)?;
        let [kind, parameters] = parts(&algorithm)?;
        let kind = kind.oid().ok()?;
        let hashed = Zeroizing::new(
            Sha1::new()
                .chain_update(&self.salt)
                .chain_update(primary.expose_secret())
                .finalize()
                .to_vec(),
        );
        if kind == PBE_SHA1_TRIPLE_DES {
            let [salt, _rounds] = parts(&parameters)?;
            let (key, iv) = triple_des_key(&hashed, salt.data)?;
            return decrypt::<TdesEde3>(&key, &iv, text.data);
        }
        if kind != PBES2 {
            return None;
        }
        let [derivation, cipher] = parts(&parameters)?;
        let [_name, derivation] = parts(&derivation)?;
        let derivation = children(&derivation)?;
        let (salt, rounds) = (
            derivation.first()?.data,
            derivation.get(1)?.clone().u32().ok()?,
        );
        let [cipher, iv] = parts(&cipher)?;
        if cipher.oid().ok()? != AES_256_CBC || rounds > MOST_ROUNDS {
            return None;
        }
        let mut key = Zeroizing::new([0u8; 32]);
        pbkdf2::pbkdf2::<Hmac<Sha256>>(&hashed, salt, rounds, &mut *key).ok()?;
        // NSS takes the encoded form for the vector: a tag, a length and 14
        // bytes.
        let encoded = [&[0x04, u8::try_from(iv.data.len()).ok()?], iv.data].concat();
        decrypt::<Aes256>(&*key, &encoded, text.data)
    }
}

impl OpenKeys {
    /// The text of a field of `logins.json`.
    pub(crate) fn decrypt(&self, field: &str) -> Option<SecretString> {
        let blob = STANDARD.decode(field).ok()?;
        let [name, algorithm, text] = parts(&whole(&blob)?)?;
        let [cipher, iv] = parts(&algorithm)?;
        let cipher = cipher.oid().ok()?;
        let mut keys = self.0.iter();
        let (_, key) = keys.find(|(known, _)| known == name.data)?;
        let key = key.expose_secret();
        let plain = if cipher == TRIPLE_DES_CBC {
            decrypt::<TdesEde3>(key.get(..24)?, iv.data, text.data)?
        } else if cipher == AES_256_CBC {
            decrypt::<Aes256>(key.get(..32)?, iv.data, text.data)?
        } else {
            return None;
        };
        Some(SecretString::from(std::str::from_utf8(&plain).ok()?))
    }
}

/// The derivation of NSS before 3.49, from the hashed password.
fn triple_des_key(hashed: &[u8], salt: &[u8]) -> Option<(Bytes, Vec<u8>)> {
    let seed = Zeroizing::new(
        Sha1::new()
            .chain_update(hashed)
            .chain_update(salt)
            .finalize()
            .to_vec(),
    );
    let mac = |parts: [&[u8]; 2]| {
        let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(&seed).ok()?;
        parts.into_iter().for_each(|part| mac.update(part));
        Some(mac.finalize().into_bytes())
    };
    let mut padded = salt.to_vec();
    padded.resize(salt.len().max(20), 0);
    let first = mac([&padded, salt])?;
    let between = mac([&padded, &[]])?;
    let second = mac([&between, salt])?;
    let both = Zeroizing::new([first, second].concat());
    Some((Zeroizing::new(both[..24].to_vec()), both[32..].to_vec()))
}

fn decrypt<C>(key: &[u8], iv: &[u8], text: &[u8]) -> Option<Bytes>
where
    C: cbc::cipher::BlockCipher + cbc::cipher::BlockDecryptMut + cbc::cipher::KeyInit,
{
    let mut buffer = Zeroizing::new(text.to_vec());
    let length = cbc::Decryptor::<C>::new_from_slices(key, iv)
        .ok()?
        .decrypt_padded_mut::<Pkcs7>(&mut buffer)
        .ok()?
        .len();
    buffer.truncate(length);
    Some(buffer)
}

fn whole(bytes: &[u8]) -> Option<Any<'_>> {
    Some(Any::from_der(bytes).ok()?.1)
}

/// What stands in a sequence.
fn children<'a>(sequence: &Any<'a>) -> Option<Vec<Any<'a>>> {
    let mut left = sequence.data;
    let mut found = Vec::new();
    while !left.is_empty() {
        let (rest, next) = Any::from_der(left).ok()?;
        found.push(next);
        left = rest;
    }
    Some(found)
}

fn parts<'a, const N: usize>(sequence: &Any<'a>) -> Option<[Any<'a>; N]> {
    children(sequence)?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Vec<u8> {
        let digits = (0..hex.len()).step_by(2);
        digits
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("a number"))
            .collect()
    }

    /// Made with OpenSSL after the description of the format, because no NSS of
    /// today writes it any more.
    #[test]
    fn opens_a_database_of_an_old_thunderbird() {
        let database = KeyDatabase {
            salt: bytes("9027cc5a2c1321de60a2d71ccde6229d1152d6d3"),
            check: bytes(
                "303c3028060b2a864886f70d010c0501033019041461c4128c816142244cd9de5f843e1d0db31e567f0201010410125f70a23fb8411aec10587fc67b013c",
            ),
            keys: Vec::new(),
        };
        assert!(database.takes(&"hunter-primary".into()));
        assert!(!database.takes(&"".into()));
    }

    #[test]
    fn reads_a_password_that_a_new_thunderbird_sealed_with_aes() {
        let keys = OpenKeys(vec![(
            b"name".to_vec(),
            SecretBox::new(Box::new(vec![7; 32])),
        )]);
        let field = "MEcEBG5hbWUwHQYJYIZIAWUDBAEqBBAAAQIDBAUGBwgJCgsMDQ4PBCBsMdjAHeoLVtKpleecIqvjKdpg7Bpf9ioJnQsPNx4zRw==";
        let read = keys.decrypt(field).expect("a password");
        assert_eq!(read.expose_secret(), "app-password-1234");
        assert!(keys.decrypt("bm90IGEgYmxvYg==").is_none());
    }
}
