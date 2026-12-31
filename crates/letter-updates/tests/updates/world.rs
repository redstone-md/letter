//! Invented releases, a clock that stands where the test puts it, and Letter.

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use letter_updates::{
    Checksum, Clock, GitHub, Installation, SUMS_FILE, SUMS_SIGNATURE_FILE, Setup, TrustedKeys,
    Updates, Version,
};
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::server::{Reply, Server};

pub const RUNNING: &str = "1.0.0";
pub const LISTING: &str = "/repos/owner/letter/releases";

pub struct TestClock(Mutex<DateTime<Utc>>);

impl Clock for TestClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("time")
    }
}

pub struct World {
    pub server: Server,
    pub clock: Arc<TestClock>,
    home: TempDir,
    pub installation: Installation,
}

/// A release, and how far it was filled.
#[derive(Clone)]
pub struct Release {
    pub version: &'static str,
    pub installation: Installation,
    pub is_draft: bool,
    /// Whether all of the file has arrived at the server.
    pub is_uploaded: bool,
    pub has_sums: bool,
    /// What the list says of the file. `None` for the truth.
    pub digest: Option<String>,
    pub signer: Option<KeyPair>,
}

impl Release {
    pub fn new(version: &'static str) -> Self {
        Self {
            version,
            installation: Installation::LinuxFolder,
            is_draft: false,
            is_uploaded: true,
            has_sums: true,
            digest: None,
            signer: None,
        }
    }

    pub fn file(&self) -> String {
        let version = Version::parse(self.version).expect("a version");
        self.installation.file_of(&version)
    }

    pub fn content(&self) -> Vec<u8> {
        self.version.as_bytes().repeat(20_000)
    }

    pub fn path(&self, name: &str) -> String {
        format!("/owner/letter/releases/download/v{}/{name}", self.version)
    }

    pub fn sums(&self) -> String {
        format!("{}  {}\n", sum(&self.content()), self.file())
    }

    fn listed(&self, published: DateTime<Utc>) -> Value {
        let asset = |name: &str, content: &[u8], digest: Option<&String>, is_there: bool| {
            json!({
                "name": name,
                "state": if is_there { "uploaded" } else { "starter" },
                "size": content.len(),
                "digest": format!("sha256:{}", digest.unwrap_or(&sum(content))),
            })
        };
        let mut assets = vec![asset(
            &self.file(),
            &self.content(),
            self.digest.as_ref(),
            self.is_uploaded,
        )];
        if self.has_sums {
            assets.push(asset(SUMS_FILE, self.sums().as_bytes(), None, true));
        }
        if self.signer.is_some() {
            assets.push(asset(SUMS_SIGNATURE_FILE, b"a signature", None, true));
        }
        json!({
            "tag_name": format!("v{}", self.version),
            "draft": self.is_draft,
            "prerelease": true,
            "published_at": published.to_rfc3339_opts(SecondsFormat::Secs, true),
            "body": format!("### Added\r\n\r\n- What is new in {}.", self.version),
            "assets": assets,
        })
    }
}

impl World {
    pub async fn new() -> Self {
        let start = "2027-03-01T09:00:00Z".parse().expect("a time");
        Self {
            server: Server::start().await,
            clock: Arc::new(TestClock(Mutex::new(start))),
            home: TempDir::new().expect("a folder"),
            installation: Installation::LinuxFolder,
        }
    }

    pub fn folder(&self) -> &Path {
        self.home.path()
    }

    pub fn wait(&self, time: TimeDelta) {
        *self.clock.0.lock().expect("time") += time;
    }

    /// Letter after a start.
    pub fn letter(&self, running: &str) -> Updates {
        self.letter_with(&self.server.address, running, None)
    }

    pub fn letter_with(&self, address: &str, running: &str, keys: Option<TrustedKeys>) -> Updates {
        let source = GitHub::new(address.parse().expect("a repository")).expect("a client");
        Updates::new(Setup {
            source: Arc::new(source),
            clock: self.clock.clone(),
            keys,
            running: Version::parse(running).expect("a version"),
            installation: self.installation,
            folder: self.folder().to_path_buf(),
        })
    }

    /// Replaces the whole list. All of them are as old as the clock says now.
    pub fn publish(&self, releases: &[Release]) {
        let published = self.clock.now();
        let listed: Vec<_> = releases.iter().map(|it| it.listed(published)).collect();
        let text = Value::from(listed).to_string().into_bytes();
        let mark = format!("\"{}\"", sum(&text));
        self.server.put(LISTING, Reply::Marked(text, mark));
        for release in releases {
            let put = |name: &str, content: Vec<u8>| {
                let path = release.path(name);
                self.server.put(&path, Reply::Content(content));
            };
            put(&release.file(), release.content());
            put(SUMS_FILE, release.sums().into_bytes());
            if let Some(keys) = &release.signer {
                let sums = release.sums();
                let signature = minisign::sign(None, &keys.sk, sums.as_bytes(), None, None)
                    .expect("a signature");
                put(SUMS_SIGNATURE_FILE, signature.into_string().into_bytes());
            }
        }
    }

    /// Paths of what was asked for so far.
    pub fn asked(&self) -> Vec<String> {
        let requests = self.server.requests();
        let path = |request: String| request.split([' ', '?']).next().map(str::to_owned);
        requests.into_iter().filter_map(path).collect()
    }

    pub fn questions(&self) -> usize {
        self.asked().iter().filter(|path| *path == LISTING).count()
    }

    /// Everything that a download could have left.
    pub fn files(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.folder().join("files")) else {
            return Vec::new();
        };
        entries
            .map(|entry| entry.expect("an entry").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }
}

fn sum(content: &[u8]) -> String {
    let (sum, _) = Checksum::of(content).expect("a checksum");
    sum.to_string()
}

pub fn new_keys() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("keys")
}
