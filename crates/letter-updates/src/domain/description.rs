use std::collections::BTreeMap;

use chrono::{DateTime, TimeDelta, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};

use super::{error::UpdateError, package::Package, platform::Platform};

/// The name under which a description lies on the server.
pub const DESCRIPTION_FILE: &str = "letter-update.json";
/// The signature of it, as minisign writes one.
pub const SIGNATURE_FILE: &str = "letter-update.json.minisig";

const FORMAT: u32 = 1;
const PRODUCT: &str = "letter";
/// Clocks differ, so a description may come from a near future.
const CLOCK_ERROR: TimeDelta = TimeDelta::days(1);

/// What a release says about itself. Unknown fields are allowed, so a later
/// Letter can add some without a new format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    format: u32,
    product: String,
    version: Version,
    published: DateTime<Utc>,
    expires: DateTime<Utc>,
    #[serde(default)]
    notes: BTreeMap<String, String>,
    packages: Vec<Package>,
}

/// Read first: the rest may look different in another format.
#[derive(Deserialize)]
struct Head {
    format: u32,
    product: String,
}

impl Description {
    /// `notes` are plain text by language, such as `en`.
    pub fn new(
        version: Version,
        published: DateTime<Utc>,
        expires: DateTime<Utc>,
        notes: BTreeMap<String, String>,
        packages: Vec<Package>,
    ) -> Result<Self, UpdateError> {
        Self {
            format: FORMAT,
            product: PRODUCT.to_owned(),
            version,
            published,
            expires,
            notes,
            packages,
        }
        .checked()
    }

    /// The same release, valid for another time.
    pub fn renewed(
        self,
        published: DateTime<Utc>,
        expires: DateTime<Utc>,
    ) -> Result<Self, UpdateError> {
        Self {
            published,
            expires,
            ..self
        }
        .checked()
    }

    pub fn to_text(&self) -> Result<String, UpdateError> {
        serde_json::to_string_pretty(self)
            .map(|text| text + "\n")
            .map_err(UpdateError::unreadable)
    }

    /// Only for text whose signature was checked.
    pub(super) fn read(text: &str) -> Result<Self, UpdateError> {
        let head: Head = serde_json::from_str(text).map_err(UpdateError::unreadable)?;
        if head.product != PRODUCT {
            return Err(UpdateError::unreadable("it describes another program"));
        }
        if head.format != FORMAT {
            return Err(UpdateError::UnknownFormat(head.format));
        }
        let description: Self = serde_json::from_str(text).map_err(UpdateError::unreadable)?;
        description.checked()
    }

    fn checked(self) -> Result<Self, UpdateError> {
        if !self.version.build.is_empty() {
            // It takes no part in the order of versions.
            return Err(UpdateError::unreadable("its version names a build"));
        }
        if self.expires <= self.published {
            return Err(UpdateError::unreadable("it was never valid"));
        }
        if self.packages.is_empty() {
            return Err(UpdateError::unreadable("it names no file"));
        }
        for (index, package) in self.packages.iter().enumerate() {
            package.check(&self.version)?;
            let earlier = &self.packages[..index];
            if earlier.iter().any(|one| one.platform == package.platform) {
                return Err(UpdateError::unreadable(format!(
                    "it names two files for {}",
                    package.platform
                )));
            }
        }
        Ok(self)
    }

    /// Whether it counts at this moment.
    pub fn check_time(&self, now: DateTime<Utc>) -> Result<(), UpdateError> {
        if now >= self.expires {
            return Err(UpdateError::Expired {
                since: self.expires,
            });
        }
        if self.published - CLOCK_ERROR > now {
            return Err(UpdateError::FromTheFuture {
                published: self.published,
            });
        }
        Ok(())
    }

    /// Refuses a way back: a server, or somebody in between, could otherwise
    /// serve an old description that was signed once.
    pub fn check_follows(&self, known: &Self) -> Result<(), UpdateError> {
        let is_older =
            self.version.cmp_precedence(&known.version).is_lt() || self.published < known.published;
        if is_older {
            return Err(UpdateError::Older {
                found: self.version.clone(),
                known: known.version.clone(),
            });
        }
        Ok(())
    }

    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn published(&self) -> DateTime<Utc> {
        self.published
    }

    pub fn packages(&self) -> &[Package] {
        &self.packages
    }

    pub fn package_for(&self, platform: &Platform) -> Option<&Package> {
        self.packages.iter().find(|one| one.platform == *platform)
    }

    /// In the language asked for, or in English.
    pub fn notes(&self, language: &str) -> Option<&str> {
        let short = language.split(['-', '_']).next().unwrap_or(language);
        [language, short, "en"]
            .into_iter()
            .find_map(|language| self.notes.get(language))
            .map(String::as_str)
    }
}
