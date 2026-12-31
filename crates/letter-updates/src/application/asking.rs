//! One question to the server, from the list of releases to an offer.

use std::time::Duration;

use semver::Version;
use tokio::time::timeout;

use super::{
    delivery::read_short,
    ports::{Listing, SourceError},
    state::{Finding, State},
    updates::{Answer, Updates},
};
use crate::domain::{
    error::UpdateError,
    release::Release,
    sums::{SUMS_FILE, SUMS_SIGNATURE_FILE, Sums},
};

const SUMS_LIMIT: usize = 64 * 1024;
/// The long signatures of newer keys have about 11 KiB.
const SIGNATURE_LIMIT: usize = 16 * 1024;
/// For everything small together.
const PATIENCE: Duration = Duration::from_secs(60);
/// More newer versions than that nobody has to know.
const REMEMBERED: usize = 5;

impl Updates {
    pub(super) async fn ask(&self) -> Result<Answer, UpdateError> {
        let now = self.clock.now();
        // Written first: a crash, or a disk that takes nothing, must not lead
        // to a question at every start.
        let (before, state) = self.memory.change(|state| {
            let before = state.rests_until(now);
            state.rest_a_day(now);
            (before, state.clone())
        })?;
        let looking = timeout(PATIENCE, self.look(state)).await;
        let looked = looking
            .unwrap_or_else(|_| Err(SourceError::Broken("it took too long".to_owned()).into()));
        let busy = match &looked {
            Err(UpdateError::Source(SourceError::Unreachable(_))) => Some(None),
            Err(UpdateError::Source(SourceError::Busy { until })) => Some(*until),
            _ => None,
        };
        if let Some(busy) = busy {
            self.memory
                .change(|state| state.rest_shortly(now, before, busy))?;
        }
        let seen = looked?;
        let offer = seen.offer(&self.reader());
        self.memory.change(|state| {
            state.answered = Some(now);
            if let Ok(Some(offer)) = &offer {
                state.highest = Some(offer.version().clone());
            }
            // An answer that cannot be used is asked for in full again.
            state.mark = seen.mark.filter(|_| offer.is_ok());
            (state.releases, state.sums) = (seen.releases, seen.sums);
            state.rest_after(now, &self.reader());
        })?;
        Ok(offer?.map_or(Answer::UpToDate, |offer| Answer::Newer(Box::new(offer))))
    }

    /// Brings the releases of a state up to date, and the checksums of the one
    /// that fits.
    async fn look(&self, mut state: State) -> Result<State, UpdateError> {
        if let Listing::New { mark, releases } = self.source.releases(state.mark.as_deref()).await?
        {
            (state.mark, state.releases) = (mark, self.newer(releases));
        }
        let reader = self.reader();
        let Finding::Complete(release) = state.finding(&reader) else {
            state.sums = None;
            return Ok(state);
        };
        let is_known = release
            .parts(self.installation, self.keys.is_some())
            .zip(state.sums.as_ref())
            .is_some_and(|(parts, sums)| {
                sums.is_the_file(&parts.sums.sha256)
                    && sums.check_signature(self.keys.as_ref()).is_ok()
            });
        if !is_known {
            state.sums = Some(self.sums_of(&release.version).await?);
        }
        Ok(state)
    }

    fn newer(&self, mut releases: Vec<Release>) -> Vec<Release> {
        releases.retain(|it| it.version.cmp_precedence(&self.running).is_gt());
        releases.sort_by(|one, other| other.version.cmp_precedence(&one.version));
        releases.truncate(REMEMBERED);
        releases
    }

    async fn sums_of(&self, version: &Version) -> Result<Sums, UpdateError> {
        let body = self.source.open(version, SUMS_FILE).await?;
        let text = read_short(body, SUMS_FILE, SUMS_LIMIT).await?;
        let mut signature = None;
        if self.keys.is_some() {
            let body = self.source.open(version, SUMS_SIGNATURE_FILE).await?;
            signature = Some(read_short(body, SUMS_SIGNATURE_FILE, SIGNATURE_LIMIT).await?);
        }
        Ok(Sums::new(text, signature))
    }
}
