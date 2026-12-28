use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_core::PortError;

/// What the program told the user outside its window without an `Alert` behind
/// it, and when: reminders, digests, accounts that are not read. A name is made
/// by the program; the same name is one signal.
///
/// A signal is noted after it was shown, so that a crash repeats it rather than
/// loses it.
pub trait SignalLog: Send + Sync {
    fn signals(&self) -> Result<HashMap<String, DateTime<Utc>>, PortError>;

    /// Notes all of them or none. A new date replaces the one before.
    fn note(&self, signals: &[(String, DateTime<Utc>)]) -> Result<(), PortError>;

    fn forget(&self, names: &[String]) -> Result<(), PortError>;
}
