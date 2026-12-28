use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{MessageKey, PortError};

use crate::model::{
    case::CaseId,
    incident::{Incident, Raised, StateEvent, Stream},
    parties::Party,
};

/// The notices that report a state, and what became of each trouble.
///
/// Notices may be noted in any order: an incident is computed from everything
/// noted so far, so reading history late leads to the same incidents. Joined
/// domains of an organisation are one party.
pub trait Incidents: Send + Sync {
    /// Notes a notice, once for each message. A further reading of the message
    /// replaces what was noted before.
    fn note(&self, event: &StateEvent) -> Result<(), PortError>;

    /// Takes a notice back, when a further reading finds no state in it.
    fn forget(&self, message: &MessageKey) -> Result<(), PortError>;

    /// Every trouble without an end, the oldest first.
    fn open(&self) -> Result<Vec<Incident>, PortError>;

    /// Troubles of a stream that ended, the newest first, for its usual length.
    fn ended(&self, stream: &Stream, limit: usize) -> Result<Vec<Incident>, PortError>;

    /// Troubles of a party that began at this moment or later, ended or not,
    /// the oldest first.
    fn started_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<Vec<Incident>, PortError>;

    /// "Tell me if open longer than 30 min"; `None` when the user set nothing.
    fn limit(&self, stream: &Stream) -> Result<Option<TimeDelta>, PortError>;

    /// `None` goes back to the usual limit.
    fn set_limit(&self, stream: &Stream, limit: Option<TimeDelta>) -> Result<(), PortError>;

    /// Notes that incidents were told, after their case was opened. One that is
    /// told already keeps its first case.
    fn raise(&self, at: DateTime<Utc>, raised: &Raised) -> Result<(), PortError>;

    /// The case that tells of the incident a notice began.
    fn told_in(&self, started_by: &MessageKey) -> Result<Option<CaseId>, PortError>;
}
