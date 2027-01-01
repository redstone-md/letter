//! Measures the rules while they work.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use letter_attention::{Place, PortError};
use letter_mail::{
    AnalysisRecord, Intake, MailError, MailStore, Origin, PendingMessage, PlaceCount,
};

/// What the analyses of fresh mail cost. A message is seen up to three times:
/// its headers, an excerpt, and all of it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tally {
    pub analyses: u32,
    pub time: Duration,
    /// Facts and reasons as they are stored.
    pub fact_bytes: u64,
    /// From the start to the first mail that needs the user.
    pub first_find: Option<Duration>,
}

/// Stands before the real intake and changes nothing about it.
pub struct Meter {
    intake: Arc<dyn Intake>,
    started: Instant,
    tally: Mutex<Tally>,
}

impl Meter {
    pub fn new(intake: Arc<dyn Intake>) -> Self {
        Self {
            intake,
            started: Instant::now(),
            tally: Mutex::default(),
        }
    }

    pub fn tally(&self) -> Tally {
        *self.locked()
    }

    /// Notes the first mail that needs the user. The stores tell it, because
    /// mail is judged again once the name of its server is learnt.
    pub fn look(&self, store: &MailStore) -> Result<(), MailError> {
        if self.locked().first_find.is_some() {
            return Ok(());
        }
        let is_found = |count: &PlaceCount| count.place == Place::NeedsMe && count.total > 0;
        if store.place_counts(None)?.iter().any(is_found) {
            self.locked().first_find = Some(self.elapsed());
        }
        Ok(())
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn locked(&self) -> MutexGuard<'_, Tally> {
        self.tally.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Intake for Meter {
    fn rule_version(&self) -> u32 {
        self.intake.rule_version()
    }

    fn together(&self, analyse: &mut dyn FnMut()) -> Result<(), PortError> {
        self.intake.together(analyse)
    }

    fn may_wait(&self, message: &PendingMessage) -> bool {
        self.intake.may_wait(message)
    }

    fn look_up(&self, message: &PendingMessage) {
        self.intake.look_up(message);
    }

    fn pending(
        &self,
        message: &PendingMessage,
        origin: Origin,
    ) -> Result<AnalysisRecord, PortError> {
        let start = Instant::now();
        let record = self.intake.pending(message, origin)?;
        let mut tally = self.locked();
        tally.analyses = tally.analyses.saturating_add(1);
        tally.time += start.elapsed();
        let bytes: usize = record.records.iter().map(|fact| fact.value.len()).sum();
        tally.fact_bytes += bytes as u64;
        Ok(record)
    }

    fn placed(
        &self,
        message: &PendingMessage,
        record: &AnalysisRecord,
        origin: Origin,
    ) -> Result<(), PortError> {
        self.intake.placed(message, record, origin)
    }
}
