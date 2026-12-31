//! Whom this Letter asks for a newer version of itself.

use std::{env, sync::Arc, thread};

use futures::channel::oneshot;
use letter_core::AppPaths;
use letter_updates::{
    GitHub, Handover, HeldFile, Installation, Repository, Setup, Start, SystemClock, TrustedKeys,
    UpdateError, Updates, Version, install,
};

/// The page of the source text, which also holds the releases.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// For tests: a server on this computer that speaks like GitHub, as in
/// `http://127.0.0.1:8000/owner/name`. No other address is taken.
const TEST_SERVER: &str = "LETTER_UPDATE_SERVER";

/// Puts a file in place; [`install`] in the real program.
pub type Installer = dyn Fn(&HeldFile, Installation) -> Result<Handover, UpdateError> + Send + Sync;

pub struct Updater {
    pub repository: Repository,
    pub updates: Arc<Updates>,
    /// Whether a new version runs, or did not come.
    pub start: Start,
    pub installer: Arc<Installer>,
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
        let start = updates.note_start().unwrap_or_else(|error| {
            tracing::warn!(%error, "nobody knows which version ran before");
            Start::Usual
        });
        Ok(Self {
            repository,
            updates: Arc::new(updates),
            start,
            installer: Arc::new(install),
        })
    }

    /// Installs on a thread of its own. The setup of Windows ends only after
    /// Letter has ended, and Letter ends only after the threads of its runtime:
    /// on one of those each would wait for the other.
    pub fn place(&self, held: HeldFile) -> oneshot::Receiver<Result<Handover, UpdateError>> {
        let (tell, told) = oneshot::channel();
        let (updates, installer) = (self.updates.clone(), self.installer.clone());
        let placing = move || {
            let handed = installer(&held, updates.installation());
            let is_placed = matches!(handed, Ok(Handover::End | Handover::StartAgain(_)));
            if !is_placed && let Err(error) = updates.give_up_placing() {
                tracing::warn!(%error, "the next start tells of this installation again");
            }
            // Nobody listens when Letter has ended meanwhile.
            let _closed = tell.send(handed);
        };
        let thread = thread::Builder::new().name("installation".to_owned());
        if let Err(error) = thread.spawn(placing) {
            tracing::error!(%error, "no thread for the installation");
        }
        told
    }
}

fn repository() -> String {
    let server = env::var(TEST_SERVER).ok();
    let server = server.filter(|server| server.starts_with("http://127.0.0.1:"));
    server.unwrap_or_else(|| REPOSITORY.to_owned())
}
