use std::{path::PathBuf, sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use semver::Version;
use tokio::{sync::Mutex, task, time::timeout};

use super::{
    delivery::{Delivery, files_folder, read_short},
    ports::{Clock, SourceError, UpdateSource},
    state::{State, StateFile},
};
use crate::domain::{
    description::{DESCRIPTION_FILE, Description, SIGNATURE_FILE},
    error::UpdateError,
    offer::Offer,
    platform::Platform,
    signature::{SignedDescription, TrustedKeys},
};

const DESCRIPTION_LIMIT: usize = 256 * 1024;
/// The long signatures of newer keys have about 11 KiB.
const SIGNATURE_LIMIT: usize = 16 * 1024;
/// For both small files together.
const PATIENCE: Duration = Duration::from_secs(60);

/// What [`Updates`] works with.
pub struct Setup {
    pub source: Arc<dyn UpdateSource>,
    pub clock: Arc<dyn Clock>,
    pub keys: TrustedKeys,
    /// The version of the running program.
    pub running: Version,
    pub platform: Platform,
    /// `AppPaths::updates_dir`. Letter owns everything in it.
    pub folder: PathBuf,
}

/// What the server said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    UpToDate,
    Newer(Box<Offer>),
}

/// The file of a newer version, complete and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteFile {
    pub path: PathBuf,
    pub version: Version,
}

/// Looks for a newer version, and brings its file when the user wants it.
///
/// One value for the whole program: two would ask twice.
pub struct Updates {
    source: Arc<dyn UpdateSource>,
    clock: Arc<dyn Clock>,
    keys: TrustedKeys,
    running: Version,
    platform: Platform,
    state: StateFile,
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
            platform: setup.platform,
            state: StateFile::in_folder(&setup.folder),
            delivery: Delivery::new(files_folder(&setup.folder)),
            asking: Mutex::default(),
            fetching: Mutex::default(),
        }
    }

    /// Asks when a day has passed. `None` when it is not time yet, or when the
    /// user did not agree: `consent` is `settings.updates.daily`.
    pub async fn ask_daily(&self, consent: Option<bool>) -> Result<Option<Answer>, UpdateError> {
        if consent != Some(true) {
            return Ok(None);
        }
        let _turn = self.asking.lock().await;
        let state = self.state.load()?;
        if state.rests_until(self.clock.now()).is_some() {
            return Ok(None);
        }
        self.ask(state).await.map(Some)
    }

    /// Asks at once, because the user pressed a button. The daily question then
    /// waits a day from now.
    pub async fn ask_now(&self) -> Result<Answer, UpdateError> {
        let _turn = self.asking.lock().await;
        self.ask(self.state.load()?).await
    }

    /// When [`Self::ask_daily`] will ask next; a moment that has come for "now".
    pub fn next_question(&self) -> Result<DateTime<Utc>, UpdateError> {
        let now = self.clock.now();
        Ok(self.state.load()?.rests_until(now).unwrap_or(now))
    }

    /// The newer version of an earlier answer, without asking anybody. `None`
    /// also when that answer has expired. Reads a small file.
    pub fn known(&self) -> Option<Offer> {
        let state = self.state.load().ok()?;
        let description = state.latest?.open(&self.keys).ok()?;
        description.check_time(self.clock.now()).ok()?;
        Offer::of(description, &self.running, &self.platform).ok()?
    }

    /// Brings the file of an offer. `on_progress` gets the bytes that have
    /// arrived. Dropping the future stops the download and leaves nothing.
    pub async fn fetch(
        &self,
        offer: &Offer,
        on_progress: impl FnMut(u64) + Send,
    ) -> Result<CompleteFile, UpdateError> {
        let _turn = self.fetching.lock().await;
        self.admit(offer.description(), &self.state.load()?)?;
        let path = match self.find(offer).await? {
            Some(path) => path,
            None => {
                self.delivery.clear()?;
                self.delivery
                    .fetch(self.source.as_ref(), offer.package(), on_progress)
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
        let Some(offer) = self.known() else {
            return Ok(None);
        };
        Ok(self.find(&offer).await?.map(|path| CompleteFile {
            path,
            version: offer.version().clone(),
        }))
    }

    async fn find(&self, offer: &Offer) -> Result<Option<PathBuf>, UpdateError> {
        let (delivery, package) = (self.delivery.clone(), offer.package().clone());
        task::spawn_blocking(move || delivery.find(&package))
            .await
            .unwrap_or_else(|error| {
                Err(UpdateError::disk(&offer.package().name)(
                    std::io::Error::other(error),
                ))
            })
    }

    async fn ask(&self, mut state: State) -> Result<Answer, UpdateError> {
        let now = self.clock.now();
        let before = state.rests_until(now);
        // Written first: a crash, or a disk that takes nothing, must not lead
        // to a question at every start.
        state.rest_a_day(now);
        self.state.save(&state)?;

        let signed = match self.download_description().await {
            Err(UpdateError::Source(error @ SourceError::Unreachable(_))) => {
                state.rest_shortly(now, before);
                self.state.save(&state)?;
                return Err(error.into());
            }
            other => other?,
        };
        let description = signed.open(&self.keys)?;
        self.admit(&description, &state)?;
        state.latest = Some(signed);
        self.state.save(&state)?;
        let offer = Offer::of(description, &self.running, &self.platform)?;
        Ok(offer.map_or(Answer::UpToDate, |offer| Answer::Newer(Box::new(offer))))
    }

    async fn download_description(&self) -> Result<SignedDescription, UpdateError> {
        let download = async {
            let body = self.source.open(DESCRIPTION_FILE).await?;
            let text = read_short(body, DESCRIPTION_FILE, DESCRIPTION_LIMIT).await?;
            // The server was reached by now, whatever happens to this one.
            let body = self.source.open(SIGNATURE_FILE).await.map_err(|error| {
                let SourceError::Unreachable(reason) = error else {
                    return error;
                };
                SourceError::Broken(reason)
            })?;
            let signature = read_short(body, SIGNATURE_FILE, SIGNATURE_LIMIT).await?;
            Ok(SignedDescription::new(text, signature))
        };
        timeout(PATIENCE, download)
            .await
            .unwrap_or_else(|_| Err(SourceError::Broken("it took too long".to_owned()).into()))
    }

    fn admit(&self, description: &Description, state: &State) -> Result<(), UpdateError> {
        description.check_time(self.clock.now())?;
        // One that no key of this program signed has nothing to say.
        match state.latest.as_ref().map(|latest| latest.open(&self.keys)) {
            Some(Ok(latest)) => description.check_follows(&latest),
            _ => Ok(()),
        }
    }
}
