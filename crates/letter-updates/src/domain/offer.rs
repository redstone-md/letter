use chrono::{DateTime, Utc};
use semver::Version;

use super::{description::Description, error::UpdateError, package::Package, platform::Platform};

/// A newer version that has a file for this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    description: Description,
    package: Package,
}

impl Offer {
    /// `None` when the version is not newer than the running one.
    pub(crate) fn of(
        description: Description,
        running: &Version,
        platform: &Platform,
    ) -> Result<Option<Self>, UpdateError> {
        if description.version().cmp_precedence(running).is_le() {
            return Ok(None);
        }
        match description.package_for(platform) {
            Some(package) => Ok(Some(Self {
                package: package.clone(),
                description,
            })),
            None => Err(UpdateError::OtherSystem {
                version: description.version().clone(),
                platform: platform.clone(),
            }),
        }
    }

    pub fn version(&self) -> &Version {
        self.description.version()
    }

    pub fn published(&self) -> DateTime<Utc> {
        self.description.published()
    }

    /// Plain text in the language asked for, or in English.
    pub fn notes(&self, language: &str) -> Option<&str> {
        self.description.notes(language)
    }

    /// How much [`Updates::fetch`](crate::Updates::fetch) will download.
    pub fn size(&self) -> u64 {
        self.package.size
    }

    pub(crate) fn description(&self) -> &Description {
        &self.description
    }

    pub(crate) fn package(&self) -> &Package {
        &self.package
    }
}
