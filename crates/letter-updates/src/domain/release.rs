use chrono::{DateTime, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};

use super::{
    checksum::Checksum,
    installation::Installation,
    sums::{SUMS_FILE, SUMS_SIGNATURE_FILE},
};

/// Far above any file of Letter. A mistake must not fill a disk either.
const LARGEST: u64 = 512 * 1024 * 1024;
/// More of the notes nobody reads in a window.
const LONGEST_NOTES: usize = 32 * 1024;

/// A file of a release that has arrived there completely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    pub name: String,
    pub size: u64,
    pub sha256: Checksum,
}

/// A published version, as the server lists it. Nothing of it is proved yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: Version,
    pub published: DateTime<Utc>,
    /// Markdown.
    pub notes: String,
    pub files: Vec<ReleaseFile>,
}

/// What a release needs before it is offered.
pub struct Parts<'a> {
    pub file: &'a ReleaseFile,
    pub sums: &'a ReleaseFile,
    /// Only asked for when Letter has a key.
    pub signature: Option<&'a ReleaseFile>,
}

impl Release {
    pub fn new(
        version: Version,
        published: DateTime<Utc>,
        mut notes: String,
        mut files: Vec<ReleaseFile>,
    ) -> Self {
        let end = notes.floor_char_boundary(LONGEST_NOTES);
        notes.truncate(end);
        files.retain(|file| (1..=LARGEST).contains(&file.size));
        Self {
            version,
            published,
            notes,
            files,
        }
    }

    /// `None` while something is missing: files take up to an hour to arrive
    /// after a release was published.
    pub fn parts(&self, installation: Installation, is_signed: bool) -> Option<Parts<'_>> {
        let find = |name: &str| self.files.iter().find(|file| file.name == name);
        let signature = find(SUMS_SIGNATURE_FILE).filter(|_| is_signed);
        if is_signed && signature.is_none() {
            return None;
        }
        Some(Parts {
            file: find(&installation.file_of(&self.version))?,
            sums: find(SUMS_FILE)?,
            signature,
        })
    }
}
