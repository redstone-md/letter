//! An invented release, a clock that stands where the test puts it, and Letter.

use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_updates::{
    Checksum, Clock, DESCRIPTION_FILE, Description, HttpSource, Package, Platform, SIGNATURE_FILE,
    Setup, TrustedKeys, Updates, Version,
};
use minisign::{KeyAlgorithm, KeyPair};
use tempfile::TempDir;

use crate::server::{Reply, Server};

pub const RUNNING: &str = "1.0.0";

pub struct TestClock(Mutex<DateTime<Utc>>);

impl Clock for TestClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("time")
    }
}

pub struct World {
    pub server: Server,
    pub clock: Arc<TestClock>,
    pub keys: KeyPair,
    home: TempDir,
}

/// What a test changes about the release it publishes.
pub struct Release {
    pub version: &'static str,
    pub system: &'static str,
    /// Days from now.
    pub published: i64,
    pub expires: i64,
}

impl Default for Release {
    fn default() -> Self {
        Self {
            version: "1.10.0",
            system: "linux",
            published: 0,
            expires: 60,
        }
    }
}

impl Release {
    pub fn file(&self) -> String {
        format!("letter-{}-{}-x86_64.zip", self.version, self.system)
    }

    pub fn content(&self) -> Vec<u8> {
        self.version.as_bytes().repeat(20_000)
    }
}

impl World {
    pub async fn new() -> Self {
        let start = "2027-03-01T09:00:00Z".parse().expect("a time");
        Self {
            server: Server::start().await,
            clock: Arc::new(TestClock(Mutex::new(start))),
            keys: new_keys(),
            home: TempDir::new().expect("a folder"),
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
        self.letter_asking(&self.server.address, running)
    }

    pub fn letter_asking(&self, address: &str, running: &str) -> Updates {
        let source = HttpSource::new(address.parse().expect("an address")).expect("a client");
        Updates::new(Setup {
            source: Arc::new(source),
            clock: self.clock.clone(),
            keys: TrustedKeys::parse(&self.keys.pk.to_base64()).expect("a key"),
            running: Version::parse(running).expect("a version"),
            platform: Platform::new("linux", "x86_64"),
            folder: self.folder().to_path_buf(),
        })
    }

    pub fn describe(&self, release: &Release) -> String {
        let (sha256, size) = Checksum::of(release.content().as_slice()).expect("a checksum");
        let package = Package {
            platform: Platform::new(release.system, "x86_64"),
            name: release.file(),
            size,
            sha256,
        };
        let day = |days| self.clock.now() + TimeDelta::days(days);
        Description::new(
            Version::parse(release.version).expect("a version"),
            day(release.published),
            day(release.expires),
            BTreeMap::from([
                ("en".to_owned(), "Finds more.".to_owned()),
                ("ru".to_owned(), "Находит больше.".to_owned()),
            ]),
            vec![package],
        )
        .and_then(|description| description.to_text())
        .expect("a description")
    }

    pub fn publish(&self, release: &Release) {
        self.publish_text(&self.describe(release), &self.keys);
        self.server
            .put(&release.file(), Reply::Content(release.content()));
    }

    /// Signs whatever it is given, as only the owner of the key can.
    pub fn publish_text(&self, text: &str, keys: &KeyPair) {
        let signature = minisign::sign(None, &keys.sk, text.as_bytes(), None, None)
            .expect("a signature")
            .into_string();
        let content = |text: &str| Reply::Content(text.as_bytes().to_vec());
        self.server.put(DESCRIPTION_FILE, content(text));
        self.server.put(SIGNATURE_FILE, content(&signature));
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

pub fn new_keys() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("keys")
}
