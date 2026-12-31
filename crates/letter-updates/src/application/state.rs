use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{Loaded, StorageError, TomlFile};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::domain::{
    error::UpdateError, installation::Installation, offer::Offer, release::Release,
    signature::TrustedKeys, sums::Sums,
};

const DAY: TimeDelta = TimeDelta::days(1);
/// A computer that wakes up often has no network yet. Without a shorter wait it
/// would miss its question each morning.
const NOBODY_ANSWERED: TimeDelta = TimeDelta::hours(1);
/// The files of a release take up to an hour to arrive.
const BEING_FILLED: TimeDelta = TimeDelta::hours(2);
/// "Later" is not "never".
pub const LATER: TimeDelta = TimeDelta::days(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) struct PutOff {
    version: Version,
    until: DateTime<Utc>,
}

/// What must outlive the program.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct State {
    rests_until: Option<DateTime<Utc>>,
    /// When the server answered last.
    pub answered: Option<DateTime<Utc>>,
    /// What the server wants to hear next time, to say only "unchanged".
    pub mark: Option<String>,
    /// The highest version that was ever offered. Nothing below it is.
    pub highest: Option<Version>,
    /// The version that ran last.
    pub ran: Option<Version>,
    /// The version that a notification of the system spoke of.
    pub announced: Option<Version>,
    pub(super) put_off: Option<PutOff>,
    /// Letter was about to end so that this version takes its place.
    pub placing: Option<Version>,
    /// Of the release that is offered.
    pub sums: Option<Sums>,
    /// Newer than the running version, the highest first.
    pub releases: Vec<Release>,
}

/// Whether "Later" with this end goes on. A clock that was put back would
/// otherwise stretch it.
pub fn is_still_later(end: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    end > now && end <= now + LATER
}

/// Who asks, which decides what fits.
pub struct Reader<'a> {
    pub running: &'a Version,
    pub installation: Installation,
    pub keys: Option<&'a TrustedKeys>,
}

/// What the releases of a [`State`] mean for a reader.
pub enum Finding<'a> {
    Nothing,
    /// There is a newer version, but its files are not there.
    BeingFilled(&'a Release),
    Complete(&'a Release),
}

impl State {
    /// `None` when it is time to ask. A clock that was put back would otherwise
    /// silence the question for a long time.
    pub fn rests_until(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.rests_until
            .filter(|end| *end > now && *end <= now + DAY)
    }

    pub fn rest_a_day(&mut self, now: DateTime<Utc>) {
        self.rests_until = Some(now + DAY);
    }

    /// Until `busy`, when the server named a time, but no longer than a day.
    /// Keeps the rest that `before` still had: the server was asked by then.
    pub fn rest_shortly(
        &mut self,
        now: DateTime<Utc>,
        before: Option<DateTime<Utc>>,
        busy: Option<DateTime<Utc>>,
    ) {
        let end = busy.max(Some(now + NOBODY_ANSWERED));
        self.rests_until = before.max(end).min(Some(now + DAY));
    }

    /// Asks again soon when a release was published just now and is not full.
    pub fn rest_after(&mut self, now: DateTime<Utc>, reader: &Reader) {
        let is_fresh = |release: &&Release| {
            release.published > now - DAY && !Self::is_complete(release, reader)
        };
        let newest = self.releases.first().filter(is_fresh);
        self.rests_until = Some(now + newest.map_or(DAY, |_| BEING_FILLED));
    }

    pub fn put_off(&mut self, version: &Version, now: DateTime<Utc>) {
        self.put_off = Some(PutOff {
            version: version.clone(),
            until: now + LATER,
        });
    }

    /// The end of "Later", when it is still ahead.
    pub fn quiet_until(&self, version: &Version, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let put_off = self.put_off.as_ref().filter(|it| it.version == *version)?;
        is_still_later(put_off.until, now).then_some(put_off.until)
    }

    fn is_complete(release: &Release, reader: &Reader) -> bool {
        let parts = release.parts(reader.installation, reader.keys.is_some());
        parts.is_some()
    }

    /// The highest version whose files are there, among those that are newer
    /// than the running one.
    pub fn finding(&self, reader: &Reader) -> Finding<'_> {
        let is_newer = |it: &&Release| it.version.cmp_precedence(reader.running).is_gt();
        let mut newer = self.releases.iter().filter(is_newer);
        let complete = newer.clone().find(|it| Self::is_complete(it, reader));
        match (complete, newer.next()) {
            (Some(release), _) => Finding::Complete(release),
            (None, Some(release)) => Finding::BeingFilled(release),
            (None, None) => Finding::Nothing,
        }
    }

    /// What can be offered by all that is known, proved anew.
    pub fn offer(&self, reader: &Reader) -> Result<Option<Offer>, UpdateError> {
        let release = match self.finding(reader) {
            Finding::Nothing => return Ok(None),
            Finding::BeingFilled(release) => {
                return Err(UpdateError::NoFile {
                    version: release.version.clone(),
                });
            }
            Finding::Complete(release) => release,
        };
        self.check_follows(&release.version)?;
        let Some(sums) = &self.sums else {
            return Err(UpdateError::NoFile {
                version: release.version.clone(),
            });
        };
        Offer::of(release, sums, reader.installation, reader.keys).map(Some)
    }

    /// Refuses a way back: whoever holds the server could otherwise serve an
    /// old version with a known fault.
    pub fn check_follows(&self, version: &Version) -> Result<(), UpdateError> {
        match &self.highest {
            Some(known) if version.cmp_precedence(known).is_lt() => Err(UpdateError::Older {
                found: version.clone(),
                known: known.clone(),
            }),
            _ => Ok(()),
        }
    }
}

pub struct StateFile(TomlFile<State>);

impl StateFile {
    pub fn in_folder(folder: &Path) -> Self {
        Self(TomlFile::new(folder.join("state.toml")))
    }

    /// A damaged file is no reason to stay without updates. The running version
    /// stays the limit downwards.
    pub fn load(&self) -> Result<State, StorageError> {
        match self.0.load_or_copy(|_| true) {
            Ok(Loaded::File(state)) => Ok(state),
            Ok(Loaded::Copy(state, error)) => {
                tracing::warn!(%error, "the copy of the update state is used");
                Ok(state)
            }
            Err(error @ StorageError::Parse { .. }) => {
                tracing::warn!(%error, "the update state starts anew");
                Ok(State::default())
            }
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, state: &State) -> Result<(), StorageError> {
        self.0.save(state)
    }
}
