use serde::{Deserialize, Serialize};

use super::{checksum::Checksum, error::UpdateError, signature::TrustedKeys};

/// The file with the checksums of all files of a release, as `sha256sum`
/// writes it.
pub const SUMS_FILE: &str = "SHA256SUMS";
/// The signature of it, as minisign writes one.
pub const SUMS_SIGNATURE_FILE: &str = "SHA256SUMS.minisig";

/// The checksums of a release as they came. They are kept in this form, so what
/// lies on the disk is checked again each time it is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sums {
    text: String,
    signature: Option<String>,
}

impl Sums {
    pub fn new(text: impl Into<String>, signature: Option<String>) -> Self {
        Self {
            text: text.into(),
            signature,
        }
    }

    pub fn is_the_file(&self, sha256: &Checksum) -> bool {
        Checksum::of_text(&self.text) == *sha256
    }

    /// Does nothing without keys: such a Letter believes GitHub.
    pub fn check_signature(&self, keys: Option<&TrustedKeys>) -> Result<(), UpdateError> {
        match (keys, &self.signature) {
            (None, _) => Ok(()),
            (Some(keys), Some(signature)) => keys.verify(&self.text, signature),
            (Some(_), None) => Err(UpdateError::NotSigned),
        }
    }

    /// Name and checksum of every file.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Checksum)> {
        self.text.lines().filter_map(|line| {
            let (sum, name) = line.split_once(' ')?;
            // The second character says how the file was read, " " or "*".
            let name = name.strip_prefix([' ', '*'])?;
            Some((name, Checksum::try_from(sum.to_owned()).ok()?))
        })
    }

    pub fn of(&self, name: &str) -> Option<Checksum> {
        let mut named = self.entries().filter(|(it, _)| *it == name);
        let (_, sum) = named.next()?;
        // Two answers are none.
        named.next().is_none().then_some(sum)
    }
}
