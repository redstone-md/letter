use std::{fmt, str::FromStr};

use semver::Version;
use thiserror::Error;
use url::Url;

use super::hosts::is_loopback;

/// Some more than the page of releases shows, in case the newest ones are
/// drafts or lack files.
const LISTED: &str = "per_page=20";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0:?} is no repository on GitHub, such as https://github.com/owner/name")]
pub struct InvalidRepository(String);

/// A public repository, by the address of its page. One on this computer is
/// for tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    page: Url,
    path: String,
}

impl Repository {
    /// Whom Letter asks, in words for the user.
    pub fn host(&self) -> &str {
        self.page.host_str().unwrap_or_default()
    }

    pub(super) fn is_local(&self) -> bool {
        is_loopback(&self.page)
    }

    pub(super) fn listing(&self) -> Url {
        let mut url = self.page.clone();
        if !self.is_local() {
            // The host is a constant, which every parser takes.
            let _always = url.set_host(Some("api.github.com"));
        }
        url.set_path(&format!("repos/{}/releases", self.path));
        url.set_query(Some(LISTED));
        url
    }

    /// The address is made here and not taken from an answer. Tags are called
    /// `v<version>`.
    pub(super) fn file(&self, version: &Version, name: &str) -> Url {
        let mut url = self.page.clone();
        url.set_path(&format!(
            "{}/releases/download/v{version}/{name}",
            self.path
        ));
        url
    }
}

impl FromStr for Repository {
    type Err = InvalidRepository;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidRepository(text.to_owned());
        let page = Url::parse(text.trim()).map_err(|_| invalid())?;
        let is_github = page.scheme() == "https"
            && page.host_str() == Some("github.com")
            && page.port().is_none();
        let is_bare = page.username().is_empty()
            && page.password().is_none()
            && page.query().is_none()
            && page.fragment().is_none();
        let path = page.path().trim_matches('/').to_owned();
        let is_part = |part: &str| {
            let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
            !part.is_empty() && part.bytes().all(is_plain)
        };
        let has_two = path.split('/').count() == 2 && path.split('/').all(is_part);
        if !(is_github || is_loopback(&page)) || !is_bare || !has_two {
            return Err(invalid());
        }
        Ok(Self { page, path })
    }
}

impl fmt::Display for Repository {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.page.fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_names_the_addresses_that_are_asked() {
        let repository: Repository = "https://github.com/owner/name"
            .parse()
            .expect("a repository");
        assert_eq!(
            repository.listing().as_str(),
            "https://api.github.com/repos/owner/name/releases?per_page=20"
        );
        assert_eq!(
            repository
                .file(&Version::new(1, 2, 0), "SHA256SUMS")
                .as_str(),
            "https://github.com/owner/name/releases/download/v1.2.0/SHA256SUMS"
        );
        for text in [
            "http://github.com/owner/name",
            "https://example.com/owner/name",
            "https://github.com/owner",
            "https://github.com/owner/name/releases",
            "https://me:word@github.com/owner/name",
        ] {
            assert!(text.parse::<Repository>().is_err(), "{text}");
        }
    }
}
