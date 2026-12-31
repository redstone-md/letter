use std::{
    fs::{self, File},
    path::PathBuf,
};

use letter_updates::{Checksum, SUMS_FILE, SUMS_SIGNATURE_FILE, Sums, TrustedKeys, UpdateError};

use crate::{error::ReleaseError, key_file::Signer};

/// The files of one release, as they were downloaded from it: programs and
/// `SHA256SUMS`.
#[derive(Debug, Clone)]
pub struct ReleaseFolder(PathBuf);

impl ReleaseFolder {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Writes the signature of `SHA256SUMS` beside it, once every file is the
    /// one that it names. Gives the names of the files.
    pub fn sign(&self, signer: &Signer) -> Result<Vec<String>, ReleaseError> {
        let text = self.read(SUMS_FILE)?;
        self.names(&Sums::new(text.as_str(), None))?;
        let path = self.0.join(SUMS_SIGNATURE_FILE);
        fs::write(&path, signer.sign(&text)?).map_err(ReleaseError::file(path))?;
        // Nothing is uploaded that programs refuse.
        self.check(&signer.trusted()?)
    }

    /// Reads everything as Letter will.
    pub fn check(&self, keys: &TrustedKeys) -> Result<Vec<String>, ReleaseError> {
        let signature = self.read(SUMS_SIGNATURE_FILE)?;
        let sums = Sums::new(self.read(SUMS_FILE)?, Some(signature));
        sums.check_signature(Some(keys))?;
        self.names(&sums)
    }

    fn names(&self, sums: &Sums) -> Result<Vec<String>, ReleaseError> {
        let mut names = Vec::new();
        for (name, expected) in sums.entries() {
            let path = self.0.join(name);
            let file = File::open(&path).map_err(ReleaseError::file(&path))?;
            let (sum, _) = Checksum::of(file).map_err(ReleaseError::file(&path))?;
            if sum != expected {
                let name = name.to_owned();
                return Err(UpdateError::Changed { name }.into());
            }
            names.push(name.to_owned());
        }
        if names.is_empty() {
            return Err(ReleaseError::NoFiles(self.0.clone()));
        }
        Ok(names)
    }

    fn read(&self, name: &str) -> Result<String, ReleaseError> {
        let path = self.0.join(name);
        fs::read_to_string(&path).map_err(ReleaseError::file(path))
    }
}
