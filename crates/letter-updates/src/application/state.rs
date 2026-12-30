use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{Loaded, StorageError, TomlFile};
use serde::{Deserialize, Serialize};

use crate::domain::signature::SignedDescription;

const DAY: TimeDelta = TimeDelta::days(1);
/// A computer that wakes up often has no network yet. Without a shorter wait it
/// would miss its question each morning.
const NOBODY_REACHED: TimeDelta = TimeDelta::hours(1);

/// What must outlive the program: when to ask next, and the newest description
/// seen, below which nothing is accepted.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct State {
    rests_until: Option<DateTime<Utc>>,
    pub latest: Option<SignedDescription>,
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

    /// Keeps the rest that `before` still had: the server was asked by then.
    pub fn rest_shortly(&mut self, now: DateTime<Utc>, before: Option<DateTime<Utc>>) {
        self.rests_until = before.max(Some(now + NOBODY_REACHED));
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
