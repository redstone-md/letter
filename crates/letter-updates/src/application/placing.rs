//! From the checked file to a version that runs.

use std::fs::File;

use semver::Version;
use tokio::task;

use super::updates::{Arrived, CompleteFile, Updates};
use crate::domain::error::UpdateError;

/// The file of a newer version, checked and held until this is dropped. On
/// Windows nobody can write to it, delete it or put another in its place
/// meanwhile.
#[derive(Debug)]
pub struct HeldFile {
    pub(crate) file: CompleteFile,
    _hold: File,
}

impl HeldFile {
    pub fn version(&self) -> &Version {
        &self.file.version
    }
}

/// What the start of the program says about the last one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Start {
    #[default]
    Usual,
    /// A newer version runs for the first time.
    Arrived(Arrived),
    /// Letter ended for this version, and the old one still runs.
    NotPlaced(Version),
}

impl Updates {
    /// The file for [`install`](crate::install), checked anew. Where Letter is
    /// replaced, it is written down first: if Letter ends for the new version
    /// and that never comes, the next start can say so.
    pub async fn hold(&self) -> Result<Option<HeldFile>, UpdateError> {
        let _turn = self.fetching.lock().await;
        let Some(offer) = self.known().offer else {
            return Ok(None);
        };
        let (delivery, wanted) = (self.delivery.clone(), offer.file().clone());
        let opening = task::spawn_blocking(move || delivery.open(&wanted));
        let opened = opening
            .await
            .map_err(|error| UpdateError::disk(&offer.file().name)(error.into()))??;
        let Some((path, hold)) = opened else {
            return Ok(None);
        };
        let version = offer.version().clone();
        if self.installation.is_replaced_by_letter() {
            self.memory
                .change(|state| state.placing = Some(version.clone()))?;
        }
        Ok(Some(HeldFile {
            file: CompleteFile { path, version },
            _hold: hold,
        }))
    }

    /// The installation came back without a new version in place, so the
    /// window tells it and the next start does not.
    pub fn give_up_placing(&self) -> Result<(), UpdateError> {
        self.memory.change(|state| state.placing = None)
    }

    /// For the start of the program, before anything else is asked of it. Each
    /// news is told once.
    pub fn note_start(&self) -> Result<Start, UpdateError> {
        self.memory.change(|state| {
            let is_below = |version: &Version| self.running.cmp_precedence(version).is_lt();
            let before = state.ran.replace(self.running.clone());
            if let Some(version) = state.placing.take().filter(is_below) {
                // Whoever wanted it now does not want to hear of it later.
                state.put_off = None;
                return Start::NotPlaced(version);
            }
            if !before.is_some_and(|before| self.running.cmp_precedence(&before).is_gt()) {
                return Start::Usual;
            }
            let mut releases = state.releases.iter();
            let this = releases.find(|it| it.version == self.running);
            Start::Arrived(Arrived {
                version: self.running.clone(),
                notes: this.map(|it| it.notes.clone()).unwrap_or_default(),
            })
        })
    }
}
