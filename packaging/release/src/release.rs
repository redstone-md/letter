use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Write,
    path::PathBuf,
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_updates::{
    Checksum, DESCRIPTION_FILE, Description, Package, SIGNATURE_FILE, SignedDescription,
    TrustedKeys, UpdateError, Version,
};

use crate::{error::ReleaseError, key_file::Signer};

/// What the files do not say by themselves.
#[derive(Debug, Clone)]
pub struct NewRelease {
    pub version: Version,
    /// Plain text by language.
    pub notes: BTreeMap<String, String>,
    pub published: DateTime<Utc>,
    /// How long programs believe the description. They refuse it afterwards,
    /// so a server cannot hide newer versions for ever.
    pub lifetime: TimeDelta,
}

/// A description that Letter would accept, with files that are the signed ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub version: Version,
    pub files: Vec<String>,
}

/// The folder whose content is uploaded: the files of one version, their
/// description and its signature.
#[derive(Debug, Clone)]
pub struct ReleaseFolder(PathBuf);

impl ReleaseFolder {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Describes every file `letter-<version>-<system>-<architecture>.<ending>`
    /// in the folder.
    pub fn describe(&self, release: NewRelease, signer: &Signer) -> Result<Checked, ReleaseError> {
        let packages = self.packages(&release.version)?;
        let description = Description::new(
            release.version,
            release.published,
            release.published + release.lifetime,
            release.notes,
            packages,
        )?;
        self.write(&description, signer, release.published)
    }

    /// Makes the same release valid for another time.
    pub fn renew(
        &self,
        now: DateTime<Utc>,
        lifetime: TimeDelta,
        signer: &Signer,
    ) -> Result<Checked, ReleaseError> {
        let description = self.signed()?.open(&signer.trusted()?)?;
        self.write(&description.renewed(now, now + lifetime)?, signer, now)
    }

    /// Reads everything as Letter will.
    pub fn check(&self, keys: &TrustedKeys, now: DateTime<Utc>) -> Result<Checked, ReleaseError> {
        let description = self.signed()?.open(keys)?;
        description.check_time(now)?;
        for package in description.packages() {
            let path = self.0.join(&package.name);
            let file = File::open(&path).map_err(ReleaseError::file(&path))?;
            let (sum, size) = Checksum::of(file).map_err(ReleaseError::file(&path))?;
            if sum != package.sha256 || size != package.size {
                let name = package.name.clone();
                return Err(UpdateError::Changed { name }.into());
            }
        }
        Ok(Checked {
            version: description.version().clone(),
            files: description
                .packages()
                .iter()
                .map(|package| package.name.clone())
                .collect(),
        })
    }

    fn packages(&self, version: &Version) -> Result<Vec<Package>, ReleaseError> {
        let folder = &self.0;
        let mut packages = Vec::new();
        for entry in fs::read_dir(folder).map_err(ReleaseError::file(folder))? {
            let entry = entry.map_err(ReleaseError::file(folder))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(platform) = Package::platform_of(&name, version) else {
                continue;
            };
            let path = entry.path();
            let file = File::open(&path).map_err(ReleaseError::file(&path))?;
            let (sha256, size) = Checksum::of(file).map_err(ReleaseError::file(&path))?;
            packages.push(Package {
                platform,
                name,
                size,
                sha256,
            });
        }
        if packages.is_empty() {
            return Err(ReleaseError::NoFiles {
                folder: folder.clone(),
                version: version.clone(),
            });
        }
        packages.sort_by(|one, other| one.name.cmp(&other.name));
        Ok(packages)
    }

    fn signed(&self) -> Result<SignedDescription, ReleaseError> {
        let read = |name: &str| {
            let path = self.0.join(name);
            fs::read_to_string(&path).map_err(ReleaseError::file(path))
        };
        Ok(SignedDescription::new(
            read(DESCRIPTION_FILE)?,
            read(SIGNATURE_FILE)?,
        ))
    }

    /// Checks what it wrote, so nothing is uploaded that programs refuse.
    fn write(
        &self,
        description: &Description,
        signer: &Signer,
        now: DateTime<Utc>,
    ) -> Result<Checked, ReleaseError> {
        let text = description.to_text()?;
        let signature = signer.sign(&text)?;
        for (name, content) in [(DESCRIPTION_FILE, &text), (SIGNATURE_FILE, &signature)] {
            let path = self.0.join(name);
            File::create(&path)
                .and_then(|mut file| file.write_all(content.as_bytes()))
                .map_err(ReleaseError::file(path))?;
        }
        self.check(&signer.trusted()?, now)
    }
}
