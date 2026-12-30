use chrono::{DateTime, Utc};
use letter_core::PortError;

use crate::model::{
    alert::{Alert, AlertId, AlertRequest},
    case::CaseId,
    parties::Party,
};

/// Which alert exists and whether it was shown. It is written before anything
/// is shown, so that a crash neither loses nor repeats an alert.
pub trait AlertBook: Send + Sync {
    /// Writes an alert as due. A request with a known mark raises the count of
    /// the standing alert instead when it comes from another message, and does
    /// nothing when it comes from the same one.
    ///
    /// The standing alert becomes due once more when the new message is
    /// confirmed and the earlier ones were not, when its sort is more urgent,
    /// or when 20 hours have passed.
    fn request(&self, at: DateTime<Utc>, request: &AlertRequest) -> Result<AlertId, PortError>;

    /// Everything not shown yet, the oldest first.
    fn due(&self) -> Result<Vec<Alert>, PortError>;

    /// Shown and not opened yet, for the repetition and the tray icon.
    fn unanswered(&self) -> Result<Vec<Alert>, PortError>;

    /// Alerts of unconfirmed senders that claim to be this party, and those of
    /// every sender nobody knows, confirmed or not, for the two limits of 5 a
    /// day in `AlertLimit`. With them all other alerts that were not left to a
    /// digest, because a guess rings only on a day that is still calm.
    fn unconfirmed_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<Vec<Alert>, PortError>;

    fn of_case(&self, case: CaseId) -> Result<Vec<Alert>, PortError>;

    /// Records that it was shown, for the first or the second time.
    fn posted(&self, id: AlertId, at: DateTime<Utc>) -> Result<(), PortError>;

    fn opened(&self, id: AlertId) -> Result<(), PortError>;

    /// Settled before it was shown.
    fn dropped(&self, id: AlertId) -> Result<(), PortError>;
}
