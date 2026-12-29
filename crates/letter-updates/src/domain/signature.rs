use std::fmt;

use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};

use super::{description::Description, error::UpdateError};

/// The public keys that Letter was built with, see `docs/domains/updates.md`.
const BUILT_IN: Option<&str> = option_env!("LETTER_UPDATE_KEYS");

/// Public keys whose signature is believed. More than one lets a new key
/// follow an old one.
#[derive(Clone)]
pub struct TrustedKeys(Vec<PublicKey>);

impl TrustedKeys {
    /// `None` when Letter was built without a key. Such a program cannot check
    /// a release and must not offer to look for one.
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
}

impl fmt::Debug for TrustedKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "TrustedKeys({})", self.0.len())
    }
}

/// A description as it came, with its signature. It is kept in this form, so
/// what lies on the disk is checked again each time it is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedDescription {
    text: String,
    signature: String,
}

impl SignedDescription {
    pub fn new(text: impl Into<String>, signature: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            signature: signature.into(),
        }
    }

    /// The only way to a description: nothing is read before it is proved.
    pub fn open(&self, keys: &TrustedKeys) -> Result<Description, UpdateError> {
        let signature = Signature::decode(&self.signature).map_err(|_| UpdateError::NotSigned)?;
        let is_signed = keys
            .0
            .iter()
            .any(|key| key.verify(self.text.as_bytes(), &signature, false).is_ok());
        if !is_signed {
            return Err(UpdateError::NotSigned);
        }
        Description::read(&self.text)
    }
}
