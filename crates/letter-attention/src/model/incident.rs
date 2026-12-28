use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{MessageKey, SourceRange};
use serde::{Deserialize, Serialize};

use super::{case::CaseId, parties::Party};

/// The pair of words that a notice belongs to. The end of a trouble has the
/// topic of its start, whatever word it uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    /// Attack started, traffic is back to normal.
    Attack,
    /// Down, up.
    Outage,
    /// Failed, passed: builds, backups, checks.
    Check,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Trouble,
    Normal,
}

/// What a notice says about the state of one thing. A mail that names two
/// states or two things has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateNotice {
    pub topic: Topic,
    pub state: ServiceState,
    /// Lowercase: an address, a host or the name of a project.
    pub object: String,
    /// The words that say it.
    pub source: SourceRange,
}

/// All notices of one sender about one thing: a row of the grouped list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Stream {
    pub party: Party,
    pub topic: Topic,
    pub object: String,
}

/// One notice in the history of its stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateEvent {
    pub message: MessageKey,
    pub stream: Stream,
    pub state: ServiceState,
    /// When the notice arrived.
    pub at: DateTime<Utc>,
    /// The visible name of the sender and the cleaned subject, for a case that
    /// may be opened when nobody has the mail at hand.
    pub who: String,
    pub title: String,
}

/// Trouble from its first notice to the first good one after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incident {
    pub stream: Stream,
    /// The notice that began it. Further ones before the end change nothing.
    pub started_by: MessageKey,
    pub started_at: DateTime<Utc>,
    /// `None` while it is open.
    pub ended_at: Option<DateTime<Utc>>,
    /// Of the notice that began it.
    pub who: String,
    pub title: String,
}

impl Incident {
    /// An incident is told when it is open for longer than this, unless the
    /// user set another limit for its stream.
    pub const LIMIT: TimeDelta = TimeDelta::hours(1);

    /// Computes the troubles of one stream, the oldest first, from its notices
    /// in any order. Only a good notice that arrived later than the first bad
    /// one ends a trouble; of two at the same moment the bad one counts as the
    /// later one.
    pub fn all_in(mut events: Vec<StateEvent>) -> Vec<Self> {
        events.sort_by(|one, other| {
            let order = |event: &StateEvent| (event.at, event.state == ServiceState::Trouble);
            order(one)
                .cmp(&order(other))
                .then_with(|| one.message.cmp(&other.message))
        });
        let mut incidents: Vec<Self> = Vec::new();
        for event in events {
            let open = incidents
                .last_mut()
                .filter(|incident| incident.ended_at.is_none());
            match (event.state, open) {
                (ServiceState::Normal, Some(open)) => open.ended_at = Some(event.at),
                (ServiceState::Trouble, None) => incidents.push(Self {
                    stream: event.stream,
                    started_by: event.message,
                    started_at: event.at,
                    ended_at: None,
                    who: event.who,
                    title: event.title,
                }),
                (ServiceState::Normal, None) | (ServiceState::Trouble, Some(_)) => {}
            }
        }
        incidents
    }
}

/// Why a pattern counts as broken (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Broken {
    OpenTooLong,
    /// "web-1: 14 attacks in an hour".
    Flapping {
        starts: u32,
    },
    /// Many things of one organisation at the same time.
    ManyAtOnce {
        objects: u32,
    },
}

/// That incidents were told to the user, so that each is told once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raised {
    pub why: Broken,
    /// `Incident::started_by` of every incident it covers.
    pub incidents: Vec<MessageKey>,
    pub case: CaseId,
}
