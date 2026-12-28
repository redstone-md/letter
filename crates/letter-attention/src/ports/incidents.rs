use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{MessageKey, PortError};

use crate::model::{
    case::CaseId,
    incident::{Incident, Raised, StateEvent, Stream, Topic},
    parties::Party,
};

/// The notices that report a state, and what became of each trouble.
///
/// Notices may be noted in any order: an incident is computed from everything
/// noted so far, so reading history late leads to the same incidents. Joined
/// domains of an organisation are one party, and every stream that is returned
/// names the organisation they belong to now.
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

    /// Every party that reported a trouble at this moment or later.
    fn parties_since(&self, since: DateTime<Utc>) -> Result<Vec<Party>, PortError>;

    /// Whether the party ever told a good end of this topic. One that only
    /// reports failures has no pattern that could break.
    fn tells_ends(&self, party: &Party, topic: Topic) -> Result<bool, PortError>;

    /// "Tell me if open longer than 30 min"; `None` when the user set nothing.
    fn limit(&self, stream: &Stream) -> Result<Option<TimeDelta>, PortError>;

    /// `None` goes back to the usual limit.
    fn set_limit(&self, stream: &Stream, limit: Option<TimeDelta>) -> Result<(), PortError>;

    /// Notes that incidents were told, after their case was opened. One that is
    /// told already keeps its first case.
    fn raise(&self, at: DateTime<Utc>, raised: &Raised) -> Result<(), PortError>;

    /// The case that tells of the incident a notice began. An incident that
    /// history made older since it was told is still the same one.
    fn told_in(&self, started_by: &MessageKey) -> Result<Option<CaseId>, PortError>;

    /// Everything a case tells of, in the order in which it was told and then
    /// began, with the first reason. `None` for a case of another kind.
    fn told_by(&self, case: CaseId) -> Result<Option<Raised>, PortError>;
}
