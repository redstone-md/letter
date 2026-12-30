use semver::Version;
use serde::{Deserialize, Serialize};

use super::{checksum::Checksum, error::UpdateError, platform::Platform};

/// Far above any file of Letter. A signed mistake must not fill a disk either.
const LARGEST: u64 = 512 * 1024 * 1024;
const LONGEST_NAME: usize = 120;

/// One file of a version, for one kind of computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    #[serde(flatten)]
    pub platform: Platform,
    /// The file lies beside the description under this name.
    pub name: String,
    pub size: u64,
    pub sha256: Checksum,
}

impl Package {
    /// What the name of a file says about its platform, for a file called
    /// `letter-<version>-<system>-<architecture>.<ending>`.
    pub fn platform_of(name: &str, version: &Version) -> Option<Platform> {
        let rest = name.strip_prefix(&format!("letter-{version}-"))?;
        let (platform, ending) = rest.split_once('.')?;
        let (system, architecture) = platform.split_once('-')?;
        let is_word = |word: &str| !word.is_empty() && !word.contains('-');
        (is_word(system) && is_word(architecture) && !ending.is_empty())
            .then(|| Platform::new(system, architecture))
    }

    /// The name becomes part of an address and of a path.
    pub(super) fn check(&self, version: &Version) -> Result<(), UpdateError> {
        let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
        let is_named_well = self.name.len() <= LONGEST_NAME
            && self.name.bytes().all(is_plain)
            && !self.name.ends_with('.')
            && Self::platform_of(&self.name, version).as_ref() == Some(&self.platform);
        if !is_named_well {
            return Err(UpdateError::unreadable(format!(
                "{:?} is no name for a file of {version} for {}",
                self.name, self.platform
            )));
        }
        if self.size == 0 || self.size > LARGEST {
            return Err(UpdateError::unreadable(format!(
                "{} has a size of {} bytes",
                self.name, self.size
            )));
        }
        Ok(())
    }
}
