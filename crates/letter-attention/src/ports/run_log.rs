use chrono::{DateTime, Utc};
use letter_core::PortError;

/// When Letter was running, for "Letter was closed from 23:10 to 08:40".
pub trait RunLog: Send + Sync {
    /// Begins a run and returns when the one before was last alive.
    fn started(&self, at: DateTime<Utc>) -> Result<Option<DateTime<Utc>>, PortError>;

    /// Called once a minute.
    fn alive(&self, at: DateTime<Utc>) -> Result<(), PortError>;
}
