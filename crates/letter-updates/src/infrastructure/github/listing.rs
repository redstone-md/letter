use chrono::{DateTime, Utc};
use semver::Version;
use serde::Deserialize;

use crate::{
    application::ports::SourceError,
    domain::{
        checksum::Checksum,
        release::{Release, ReleaseFile},
    },
};

/// The fields of `GET /repos/{owner}/{repo}/releases` that Letter reads.
#[derive(Deserialize)]
struct Entry {
    tag_name: String,
    draft: bool,
    published_at: Option<DateTime<Utc>>,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    /// `uploaded` once all of it is there.
    state: String,
    size: u64,
    digest: Option<String>,
}

/// Whether a release counts as a prerelease makes no difference: all of them
/// are, for now. A tag that is no version belongs to something else.
pub(super) fn read(text: &str) -> Result<Vec<Release>, SourceError> {
    let entries: Vec<Entry> =
        serde_json::from_str(text).map_err(|error| SourceError::Unreadable(error.to_string()))?;
    let published = entries.into_iter().filter(|entry| !entry.draft);
    Ok(published.filter_map(release).collect())
}

fn release(entry: Entry) -> Option<Release> {
    let version = Version::parse(entry.tag_name.strip_prefix('v')?).ok()?;
    if !version.build.is_empty() {
        // It takes no part in the order of versions.
        return None;
    }
    let files = entry.assets.into_iter().filter_map(file).collect();
    let notes = entry.body.unwrap_or_default().replace("\r\n", "\n");
    Some(Release::new(version, entry.published_at?, notes, files))
}

/// A file without a digest cannot be checked, so it is as good as missing.
fn file(asset: Asset) -> Option<ReleaseFile> {
    if asset.state != "uploaded" {
        return None;
    }
    let digest = asset.digest?;
    let sum = digest.strip_prefix("sha256:")?.to_owned();
    Some(ReleaseFile {
        name: asset.name,
        size: asset.size,
        sha256: Checksum::try_from(sum).ok()?,
    })
}
