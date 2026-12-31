use std::{path::PathBuf, sync::Arc};

use chrono::{DateTime, Utc};
use semver::Version;
use tokio::{sync::Mutex, task};

use super::{
    delivery::{Delivery, files_folder},
    memory::Memory,
    ports::{Clock, ReleaseSource},
    state::Reader,
};
use crate::domain::{
    error::UpdateError, installation::Installation, offer::Offer, signature::TrustedKeys,
};

/// What [`Updates`] works with.
pub struct Setup {
    pub source: Arc<dyn ReleaseSource>,
    pub clock: Arc<dyn Clock>,
    /// With keys, a release needs their signature as well.
    pub keys: Option<TrustedKeys>,
    /// The version of the running program.
    pub running: Version,
    pub installation: Installation,
    /// `AppPaths::updates_dir`. Letter owns everything in it.
    pub folder: PathBuf,
}

/// What the server said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    UpToDate,
    Newer(Box<Offer>),
}

/// What an earlier answer left.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    pub offer: Option<Offer>,
    /// The user wants to hear of the offer later.
    pub is_put_off: bool,
    /// When the server answered last.
    pub answered: Option<DateTime<Utc>>,
}

/// The file of a newer version, complete and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteFile {
    pub path: PathBuf,
    pub version: Version,
}

/// The first start of a version that took the place of an older one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrived {
    pub version: Version,
    /// Markdown; empty when Letter did not bring the version itself.
    pub notes: String,
}

/// Looks for a newer version, and brings its file when the user wants it.
///
/// One value for the whole program: two would ask twice.
pub struct Updates {
    pub(super) source: Arc<dyn ReleaseSource>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) keys: Option<TrustedKeys>,
    pub(super) running: Version,
    pub(super) installation: Installation,
    pub(super) memory: Memory,
    delivery: Delivery,
    asking: Mutex<()>,
    fetching: Mutex<()>,
}

impl Updates {
    pub fn new(setup: Setup) -> Self {
        Self {
            source: setup.source,
            clock: setup.clock,
            keys: setup.keys,
            running: setup.running,
            installation: setup.installation,
            memory: Memory::in_folder(&setup.folder),
            delivery: Delivery::new(files_folder(&setup.folder)),
            asking: Mutex::default(),
            fetching: Mutex::default(),
        }
    }

    pub fn installation(&self) -> Installation {
        self.installation
    }

    pub(super) fn reader(&self) -> Reader<'_> {
        Reader {
            running: &self.running,
            installation: self.installation,
            keys: self.keys.as_ref(),
        }
    }

    /// For the start of the program, before anything else is asked of it.
    /// Tells once that another version ran before.
    pub fn note_start(&self) -> Result<Option<Arrived>, UpdateError> {
        self.memory.change(|state| {
            let before = state.ran.replace(self.running.clone())?;
            self.running.cmp_precedence(&before).is_gt().then(|| {
                let mut releases = state.releases.iter();
                let this = releases.find(|it| it.version == self.running);
                Arrived {
                    version: self.running.clone(),
                    notes: this.map(|it| it.notes.clone()).unwrap_or_default(),
                }
            })
        })
    }

    /// Asks when a day has passed. `None` when it is not time yet, or when the
    /// user does not want it.
    pub async fn ask_daily(&self, is_wanted: bool) -> Result<Option<Answer>, UpdateError> {
        if !is_wanted {
            return Ok(None);
        }
        let _turn = self.asking.lock().await;
        if self.memory.read()?.rests_until(self.clock.now()).is_some() {
            return Ok(None);
        }
        self.ask().await.map(Some)
    }

    /// Asks at once, because the user pressed a button. The daily question then
    /// waits a day from now.
    pub async fn ask_now(&self) -> Result<Answer, UpdateError> {
        let _turn = self.asking.lock().await;
        self.ask().await
    }

    /// When [`Self::ask_daily`] will ask next; a moment that has come for "now".
    pub fn next_question(&self) -> Result<DateTime<Utc>, UpdateError> {
        let now = self.clock.now();
        Ok(self.memory.read()?.rests_until(now).unwrap_or(now))
    }

    /// What earlier answers said, without asking anybody. Reads a small file.
    pub fn known(&self) -> Known {
        let state = self.memory.read().unwrap_or_default();
        let offer = state.offer(&self.reader()).ok().flatten();
        Known {
            is_put_off: offer
                .as_ref()
                .is_some_and(|offer| state.is_put_off(offer.version(), self.clock.now())),
            offer,
            answered: state.answered,
        }
    }

    /// "Later": [`Known::is_put_off`] for some days.
    pub fn put_off(&self, version: &Version) -> Result<(), UpdateError> {
        let now = self.clock.now();
        self.memory.change(|state| state.put_off(version, now))
    }

    /// Whether a notification may speak of this version. True only once.
    pub fn may_announce(&self, version: &Version) -> Result<bool, UpdateError> {
        self.memory
            .change(|state| state.announced.replace(version.clone()).as_ref() != Some(version))
    }

    /// Brings the file of an offer. `on_progress` gets the bytes that have
    /// arrived. Dropping the future stops the download and leaves nothing.
    pub async fn fetch(
        &self,
        offer: &Offer,
        on_progress: impl FnMut(u64) + Send,
    ) -> Result<CompleteFile, UpdateError> {
        let _turn = self.fetching.lock().await;
        self.memory.read()?.check_follows(offer.version())?;
        let path = match self.find(offer).await? {
            Some(path) => path,
            None => {
                self.delivery.clear()?;
                self.delivery
                    .fetch(self.source.as_ref(), offer, on_progress)
                    .await?
            }
        };
        Ok(CompleteFile {
            path,
            version: offer.version().clone(),
        })
    }

    /// The file that waits to be installed. It is checked anew, so call this
    /// right before using it and not once for the whole session.
    pub async fn ready(&self) -> Result<Option<CompleteFile>, UpdateError> {
        let _turn = self.fetching.lock().await;
        self.waiting().await
    }

    /// Removes the file of a version that is installed by now, and what a crash
    /// left. For the start of the program.
    pub async fn tidy(&self) -> Result<(), UpdateError> {
        let _turn = self.fetching.lock().await;
        if self.waiting().await?.is_none() {
            self.delivery.clear()?;
        }
        Ok(())
    }

    async fn waiting(&self) -> Result<Option<CompleteFile>, UpdateError> {
        let Some(offer) = self.known().offer else {
            return Ok(None);
        };
        Ok(self.find(&offer).await?.map(|path| CompleteFile {
            path,
            version: offer.version().clone(),
        }))
    }

    async fn find(&self, offer: &Offer) -> Result<Option<PathBuf>, UpdateError> {
        let (delivery, file) = (self.delivery.clone(), offer.file().clone());
        task::spawn_blocking(move || delivery.find(&file))
            .await
            .unwrap_or_else(|error| {
                Err(UpdateError::disk(&offer.file().name)(
                    std::io::Error::other(error),
                ))
            })
    }
}
