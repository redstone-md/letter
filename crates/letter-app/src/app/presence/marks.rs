//! Writes down what was told and what is settled.

use chrono::{DateTime, Utc};
use letter_attention::{AlertBook as _, PortError, SignalLog as _};
use letter_work::WorkStore;

use super::plan::{Ending, Marks, Plan};

impl Plan {
    /// Writes what the look found settled.
    pub fn settle(&self, work: &WorkStore, now: DateTime<Utc>) -> Result<(), PortError> {
        for (alert, ending) in &self.ended {
            match ending {
                Ending::Opened => unless_gone(work.opened(*alert))?,
                Ending::Dropped => unless_gone(work.dropped(*alert))?,
            }
        }
        self.marks.write(work, now)
    }
}

impl Marks {
    pub fn write(&self, work: &WorkStore, now: DateTime<Utc>) -> Result<(), PortError> {
        for alert in &self.alerts {
            unless_gone(work.posted(*alert, now))?;
        }
        if !self.notes.is_empty() {
            work.note(&self.notes)?;
        }
        if !self.forgotten.is_empty() {
            work.forget(&self.forgotten)?;
        }
        Ok(())
    }
}

/// A case may be withdrawn while its alert is told. Nothing is left to mark
/// then, and the other marks have to be written all the same.
fn unless_gone(written: Result<(), PortError>) -> Result<(), PortError> {
    match written {
        Err(PortError::NotFound(_)) => Ok(()),
        written => written,
    }
}
