use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use letter_updates::TrustedKeys;
use minisign::{KeyAlgorithm, KeyPair, PublicKey, SecretKey, SecretKeyBox};

use crate::error::ReleaseError;

/// The private key on the disk, protected by a password. It never lies in a
/// repository: neither made there nor read from there.
#[derive(Debug, Clone)]
pub struct KeyFile(PathBuf);

impl KeyFile {
    pub fn at(path: &Path) -> Result<Self, ReleaseError> {
        let name = path
            .file_name()
            .ok_or_else(|| ReleaseError::file(path)(io::ErrorKind::InvalidInput.into()))?;
        let folder = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => Path::new("."),
        };
        // Links are followed, or one could lead into the repository.
        let folder = folder.canonicalize().map_err(ReleaseError::file(folder))?;
        let mut key = folder.join(name);
        if key.is_symlink() {
            key = key.canonicalize().map_err(ReleaseError::file(&key))?;
        }
        let repository = key.ancestors().find(|folder| folder.join(".git").exists());
        if let Some(repository) = repository {
            return Err(ReleaseError::KeyInRepository {
                repository: repository.to_path_buf(),
                key,
            });
        }
        Ok(Self(key))
    }

    /// Makes a new key and returns the public one. Without a password it is
    /// asked for on the terminal.
    pub fn create(&self, password: Option<String>) -> Result<String, ReleaseError> {
        if self.0.exists() {
            return Err(ReleaseError::KeyExists(self.0.clone()));
        }
        // Ed25519 is what every version of the minisign program can check.
        let pair = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, password)?;
        let text = pair
            .sk
            .to_box(Some("Letter: private key for releases"))?
            .into_string();
        let folder = self.0.parent().unwrap_or(Path::new("."));
        // A temporary file can be read by its owner only, and keeps that.
        let mut file =
            tempfile::NamedTempFile::new_in(folder).map_err(ReleaseError::file(folder))?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.as_file().sync_all())
            .map_err(ReleaseError::file(&self.0))?;
        file.persist_noclobber(&self.0)
            .map_err(|error| ReleaseError::file(&self.0)(error.error))?;
        Ok(pair.pk.to_base64())
    }

    pub fn unlock(&self, password: Option<String>) -> Result<Signer, ReleaseError> {
        let text = fs::read_to_string(&self.0).map_err(ReleaseError::file(&self.0))?;
        let secret = SecretKeyBox::from_string(&text)?.into_secret_key(password)?;
        Ok(Signer { secret })
    }
}

/// A key that is ready to sign.
#[derive(Debug)]
pub struct Signer {
    secret: SecretKey,
}

impl Signer {
    pub fn sign(&self, text: &str) -> Result<String, ReleaseError> {
        Ok(minisign::sign(None, &self.secret, text.as_bytes(), None, None)?.into_string())
    }

    /// What a program believes that was built with this key.
    pub fn trusted(&self) -> Result<TrustedKeys, ReleaseError> {
        let public = PublicKey::from_secret_key(&self.secret)?;
        Ok(TrustedKeys::parse(&public.to_base64())?)
    }
}
