use chrono::{DateTime, Utc};
use semver::Version;

use super::{
    error::UpdateError,
    installation::Installation,
    release::{Release, ReleaseFile},
    signature::TrustedKeys,
    sums::Sums,
};

/// A newer version whose file for this computer is known and proved as far as
/// it can be before the download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    version: Version,
    published: DateTime<Utc>,
    notes: String,
    file: ReleaseFile,
}

impl Offer {
    /// What the server says of the files and what `sums` says have to agree.
    pub(crate) fn of(
        release: &Release,
        sums: &Sums,
        installation: Installation,
        keys: Option<&TrustedKeys>,
    ) -> Result<Self, UpdateError> {
        let parts = release.parts(installation, keys.is_some());
        let parts = parts.ok_or_else(|| UpdateError::NoFile {
            version: release.version.clone(),
        })?;
        let changed = |file: &ReleaseFile| UpdateError::Changed {
            name: file.name.clone(),
        };
        if !sums.is_the_file(&parts.sums.sha256) {
            return Err(changed(parts.sums));
        }
        sums.check_signature(keys)?;
        if sums.of(&parts.file.name).as_ref() != Some(&parts.file.sha256) {
            return Err(changed(parts.file));
        }
        Ok(Self {
            version: release.version.clone(),
            published: release.published,
            notes: release.notes.clone(),
            file: parts.file.clone(),
        })
    }

    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn published(&self) -> DateTime<Utc> {
        self.published
    }

    /// The release notes in Markdown, as they were written. Not to be trusted
    /// with more than being shown as text.
    pub fn notes(&self) -> &str {
        &self.notes
    }

    /// How much [`Updates::fetch`](crate::Updates::fetch) will download.
    pub fn size(&self) -> u64 {
        self.file.size
    }

    pub(crate) fn file(&self) -> &ReleaseFile {
        &self.file
    }
}
