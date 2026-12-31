//! Whom this Letter asks for a newer version of itself.

use std::{env, sync::Arc};

use letter_core::AppPaths;
use letter_updates::{
    Arrived, GitHub, Installation, Repository, Setup, SystemClock, TrustedKeys, Updates, Version,
};

/// The page of the source text, which also holds the releases.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// For tests: a server on this computer that speaks like GitHub, as in
/// `http://127.0.0.1:8000/owner/name`. No other address is taken.
const TEST_SERVER: &str = "LETTER_UPDATE_SERVER";

pub struct Updater {
    pub repository: Repository,
    pub updates: Arc<Updates>,
    /// This is the first start of a new version.
    pub arrived: Option<Arrived>,
}

impl Updater {
    pub fn new(paths: &AppPaths) -> Option<Self> {
        Self::asking(&repository(), paths)
            .inspect_err(|error| tracing::error!(%error, "nobody is asked for updates"))
            .ok()
    }

    fn asking(repository: &str, paths: &AppPaths) -> anyhow::Result<Self> {
        let repository: Repository = repository.parse()?;
        let updates = Updates::new(Setup {
            source: Arc::new(GitHub::new(repository.clone())?),
            clock: Arc::new(SystemClock),
            keys: TrustedKeys::built_in()?,
            running: Version::parse(env!("CARGO_PKG_VERSION"))?,
            installation: Installation::current(),
            folder: paths.updates_dir(),
        });
        let arrived = updates.note_start().unwrap_or_else(|error| {
            tracing::warn!(%error, "nobody knows which version ran before");
            None
        });
        Ok(Self {
            repository,
            updates: Arc::new(updates),
            arrived,
        })
    }
}

fn repository() -> String {
    let server = env::var(TEST_SERVER).ok();
    let server = server.filter(|server| server.starts_with("http://127.0.0.1:"));
    server.unwrap_or_else(|| REPOSITORY.to_owned())
}
