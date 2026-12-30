use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use letter_core::PortError;
use url::Url;

use crate::domain::unsubscribe::{
    NewUnsubscribe, Newsletter, Unsubscribe, UnsubscribeId, UnsubscribeResult,
};

/// Newsletters that the user leaves, on `work.db`.
pub trait UnsubscribeLog: Send + Sync {
    /// Writes a wish down. A newsletter that has one keeps it: it is asked once.
    fn wish(&self, at: DateTime<Utc>, wish: &NewUnsubscribe) -> Result<UnsubscribeId, PortError>;

    /// `Held` wishes whose time has come, the oldest first.
    fn due(&self, now: DateTime<Utc>) -> Result<Vec<Unsubscribe>, PortError>;

    /// When the next `Held` one is due.
    fn next_due(&self) -> Result<Option<DateTime<Utc>>, PortError>;

    /// Makes a `Held` wish `Working`, by one atomic change: of two processes
    /// only one goes on. False when it was taken back or taken.
    fn begin(&self, id: UnsubscribeId) -> Result<bool, PortError>;

    /// Notes that nothing could go out yet. Counts an attempt.
    fn put_off(
        &self,
        id: UnsubscribeId,
        until: DateTime<Utc>,
        result: &UnsubscribeResult,
    ) -> Result<(), PortError>;

    /// Notes how it ended. Counts an attempt.
    fn end(
        &self,
        id: UnsubscribeId,
        at: DateTime<Utc>,
        result: &UnsubscribeResult,
    ) -> Result<(), PortError>;

    /// Forgets a wish that did not go out. False when it is too late.
    fn take_back(&self, id: UnsubscribeId) -> Result<bool, PortError>;

    /// The user says yes to a wish that is `Asking`.
    fn confirm(&self, id: UnsubscribeId, send_after: DateTime<Utc>) -> Result<(), PortError>;

    /// Called once at the start. `Working` becomes `Ended` and unclear, `Held`
    /// becomes `Asking` when it was never tried. Returns those that ask.
    fn restarted(&self, now: DateTime<Utc>) -> Result<Vec<Unsubscribe>, PortError>;

    /// Everything, the newest first.
    fn wishes(&self) -> Result<Vec<Unsubscribe>, PortError>;

    fn wish_about(&self, newsletter: &Newsletter) -> Result<Option<Unsubscribe>, PortError>;

    /// A mail of the newsletter came although the time for it was over. The
    /// first one counts.
    fn wrote_again(&self, id: UnsubscribeId, at: DateTime<Utc>) -> Result<(), PortError>;

    /// Forgets an ended wish: the user has the newsletter again.
    fn forget(&self, newsletter: &Newsletter) -> Result<(), PortError>;
}

/// Sends the request of RFC 8058. The address was checked, and a signature
/// vouches for it.
pub trait OneClick: Send + Sync {
    /// Never fails: what went wrong is a `NotNow`, `Refused` or `Unclear`.
    fn request(&self, url: Url) -> BoxFuture<'_, UnsubscribeResult>;
}
