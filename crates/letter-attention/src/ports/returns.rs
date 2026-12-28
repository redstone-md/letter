use chrono::{DateTime, Utc};
use letter_core::PortError;

use crate::model::returns::{NewReturn, Return, ReturnId, ReturnItem};

/// What was put away with "Later".
pub trait Returns: Send + Sync {
    /// Puts an item away, replacing an earlier date for the same item.
    fn put_away(&self, at: DateTime<Utc>, item: &NewReturn) -> Result<ReturnId, PortError>;

    /// Everything that is away, the nearest date first.
    fn waiting(&self) -> Result<Vec<Return>, PortError>;

    fn of(&self, item: &ReturnItem) -> Result<Option<Return>, PortError>;

    /// Everything due at a moment. It stays due until `brought_back`.
    fn due(&self, now: DateTime<Utc>) -> Result<Vec<Return>, PortError>;

    /// Ends the wait, by date, by an answer or by the user.
    fn brought_back(&self, id: ReturnId, at: DateTime<Utc>) -> Result<(), PortError>;
}
