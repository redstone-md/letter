use std::fmt;

use minisign_verify::{PublicKey, Signature};

use super::error::UpdateError;

/// The public keys that Letter was built with, see `docs/domains/updates.md`.
const BUILT_IN: Option<&str> = option_env!("LETTER_UPDATE_KEYS");

/// Public keys whose signature is believed. More than one lets a new key
/// follow an old one.
#[derive(Clone)]
pub struct TrustedKeys(Vec<PublicKey>);

impl TrustedKeys {
    /// `None` when Letter was built without a key. Such a program believes what
    /// GitHub serves.
    pub fn built_in() -> Result<Option<Self>, UpdateError> {
        BUILT_IN
            .filter(|keys| !keys.trim().is_empty())
            .map(Self::parse)
            .transpose()
    }

    /// Reads the keys as minisign prints them, separated by commas or spaces.
    pub fn parse(text: &str) -> Result<Self, UpdateError> {
        let keys: Vec<_> = text
            .split([',', ' ', '\n'])
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(|key| {
                PublicKey::from_base64(key).map_err(|_| UpdateError::InvalidKey(key.to_owned()))
            })
            .collect::<Result<_, _>>()?;
        if keys.is_empty() {
            return Err(UpdateError::InvalidKey(text.to_owned()));
        }
        Ok(Self(keys))
    }

    pub fn verify(&self, text: &str, signature: &str) -> Result<(), UpdateError> {
        let signature = Signature::decode(signature).map_err(|_| UpdateError::NotSigned)?;
        let mut keys = self.0.iter();
        let is_signed = keys.any(|key| key.verify(text.as_bytes(), &signature, false).is_ok());
        is_signed.then_some(()).ok_or(UpdateError::NotSigned)
    }
}

impl fmt::Debug for TrustedKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "TrustedKeys({})", self.0.len())
    }
}
