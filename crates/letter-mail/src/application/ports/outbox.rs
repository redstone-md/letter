use chrono::{DateTime, Utc};
use letter_core::PortError;

use crate::domain::{
    outgoing::{Filing, NewOutgoing, Outgoing, OutgoingId, SendResult},
    send_plan::SendPlan,
};

/// Mail on its way out, on `work.db`. Everything stands here before its first
/// byte leaves the computer.
///
/// `SendResult::NotNow` and `KeysLocked` leave a message `Held` until a later
/// moment,
/// `Accepted` makes it `Sent`, `Refused` makes it `Failed`.
pub trait OutboxLog: Send + Sync {
    /// Adding the same Message-ID again gives the entry that exists.
    ///
    /// A draft has one entry, so that a key pressed twice sends one message.
    /// While nothing of it went out, the new text takes the place of the old one
    /// under the same id. Once the server may have it, the entry stays as it is,
    /// unless the new one `replaces_unclear`: then it takes over the result as
    /// well, so that nobody forgets that the old text may have arrived.
    fn add(&self, at: DateTime<Utc>, mail: &NewOutgoing) -> Result<OutgoingId, PortError>;

    /// Takes the oldest message whose time has come and makes it `Sending`, by
    /// one atomic change: of two processes only one gets it. Messages later than
    /// `NewOutgoing::LATEST`, after a long sleep of the computer, become
    /// `Asking` instead. A planned one counts from its plan, also when it was
    /// tried in vain meanwhile.
    fn take(&self, now: DateTime<Utc>) -> Result<Option<Outgoing>, PortError>;

    /// Notes that a message that was taken is about to go to its server. Before
    /// that nothing can have arrived.
    fn depart(&self, id: OutgoingId) -> Result<(), PortError>;

    /// Writes down how an attempt ended. `retry_at` counts for `NotNow` and
    /// `KeysLocked` only.
    /// `Accepted` counts in every state, because the message is out; all other
    /// results only for a message that is being sent.
    ///
    /// The Message-ID names the message, because the text behind an
    /// `OutgoingId` can change meanwhile. A late answer about the old text must
    /// not mark the new one as sent.
    fn finish(
        &self,
        rfc_id: &str,
        at: DateTime<Utc>,
        result: &SendResult,
        retry_at: DateTime<Utc>,
    ) -> Result<(), PortError>;

    /// Takes a message out again, for undo, for editing it and for giving up.
    /// `None` when it is being sent or was sent: then it is too late.
    fn recall(&self, id: OutgoingId) -> Result<Option<Outgoing>, PortError>;

    /// Lets a message go out from this moment on, which the user confirmed or
    /// wants to be tried again: `Asking`, `Failed` and `Unclear` become `Held`.
    /// A `Held` one gets the new moment. What is being sent or was sent stays.
    /// A plan for later is dropped.
    fn release(&self, id: OutgoingId, send_after: DateTime<Utc>) -> Result<(), PortError> {
        self.reschedule(id, send_after, None, None, true).map(drop)
    }

    /// The same with a plan, and with a source that bears another date. False
    /// when nothing changed: the message is being sent or was sent, or it is
    /// `Unclear` and the user did not say that it `may_repeat`. State and moment
    /// change together, so a message that goes out meanwhile is not touched.
    ///
    /// An `Unclear` message keeps its source whatever `raw` says: it may have
    /// arrived, and a second one has to be the same.
    fn reschedule(
        &self,
        id: OutgoingId,
        send_after: DateTime<Utc>,
        plan: Option<SendPlan>,
        raw: Option<&[u8]>,
        may_repeat: bool,
    ) -> Result<bool, PortError>;

    /// Called once at the start, by the process that owns the outbox. `Sending`
    /// becomes `Unclear`, and `Held` when it did not `depart`. `Held` becomes `Asking` when Letter was closed during
    /// the undo time or the message is later than `NewOutgoing::LATEST`; mail
    /// for later and mail that waits for the network stays `Held`. Returns
    /// everything that the user has to decide, refused mail included, without
    /// sources.
    fn after_restart(&self, now: DateTime<Utc>) -> Result<Vec<Outgoing>, PortError>;

    /// Notes the copy in the Sent folder. The source of a message that is sent
    /// and filed is dropped; its line stays for the journal.
    fn filed(&self, id: OutgoingId, filing: Filing) -> Result<(), PortError>;

    /// Sent messages without a copy in the Sent folder, without sources.
    fn unfiled(&self) -> Result<Vec<Outgoing>, PortError>;

    fn outgoing(&self, id: OutgoingId) -> Result<Option<Outgoing>, PortError>;

    /// Everything that is not sent, the oldest first, without sources. An unclear
    /// message whose draft was thrown away is left out until the draft is back.
    fn unsent(&self) -> Result<Vec<Outgoing>, PortError>;

    /// What was sent since a moment, the newest first, without its source.
    fn sent_since(&self, since: DateTime<Utc>) -> Result<Vec<Outgoing>, PortError>;

    /// When the next held message has to go out.
    fn next_at(&self) -> Result<Option<DateTime<Utc>>, PortError>;
}
