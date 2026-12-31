use chrono::TimeDelta;
use letter_core::MessageKey;

use crate::{
    domain::texts::Fields,
    model::{
        alert::{AlertCause, AlertRequest, AlertSort},
        case::CaseDraft,
        deadline::AnswerWay,
        incident::{Broken, Incident, Raised},
        parties::{ObjectKind, OwnObject},
        reason::{Reason, ReasonValue, Rule},
    },
};

const MAX_OBJECTS: usize = 20;
/// What is told so late belongs into the next digest.
const LONG_AGO: TimeDelta = TimeDelta::days(7);

/// Something that should have ended, with the case and the alert that tell it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenPattern {
    /// The case is opened for this message, the notice of the first trouble. It
    /// stays the same while the pattern grows.
    pub message: MessageKey,
    pub why: Broken,
    /// Every trouble that its case tells of.
    pub incidents: Vec<MessageKey>,
    pub content: CaseDraft,
    pub alert: AlertRequest,
}

impl BrokenPattern {
    /// `untold` are the new troubles, the oldest first; without one there is
    /// nothing to tell. `standing` is the case that already tells of others.
    pub(super) fn new(
        why: Broken,
        untold: &[Incident],
        standing: Option<&Raised>,
        length: Option<(TimeDelta, Option<TimeDelta>)>,
    ) -> Option<Self> {
        let first = untold.first()?;
        let mut incidents = standing.map_or_else(Vec::new, |raised| raised.incidents.clone());
        incidents.extend(untold.iter().map(|incident| incident.started_by.clone()));
        let message = incidents.first()?.clone();
        let mut objects: Vec<OwnObject> = Vec::new();
        for object in untold.iter().flat_map(named) {
            if objects.len() < MAX_OBJECTS && !objects.contains(&object) {
                objects.push(object);
            }
        }
        let is_old = length.is_some_and(|(open_for, _)| open_for > LONG_AGO);
        Some(Self {
            why,
            incidents,
            content: CaseDraft {
                party: first.stream.party.clone(),
                who: first.who.clone(),
                title: first.title.clone(),
                account: message.account().clone(),
                due: None,
                has_countdown: false,
                consequence: None,
                answer_way: AnswerWay::Unknown,
                case_number: None,
                matter: None,
                objects,
                reasons: vec![reason(why, length)],
                invitation: None,
            },
            alert: AlertRequest {
                sort: if is_old {
                    AlertSort::Digest
                } else {
                    AlertSort::Collected
                },
                cause: AlertCause::OpenTooLong,
                message: message.clone(),
                case: None,
                party: first.stream.party.clone(),
                mark: mark(why, &message),
                text: None,
                is_unconfirmed: false,
                is_from_stranger: false,
            },
            message,
        })
    }
}

fn reason(why: Broken, length: Option<(TimeDelta, Option<TimeDelta>)>) -> Reason {
    let minutes = |length: TimeDelta| u32::try_from(length.num_minutes()).unwrap_or(u32::MAX);
    let value = match why {
        Broken::OpenTooLong => {
            let (open_for, usual) = length.unwrap_or_default();
            ReasonValue::OpenFor {
                minutes: minutes(open_for),
                usual: usual.map(minutes),
            }
        }
        Broken::Flapping { starts } => ReasonValue::Flapping { starts },
        Broken::ManyAtOnce { objects } => ReasonValue::ManyAtOnce { objects },
    };
    Reason {
        rule: Rule::BrokenPattern,
        value,
        source: None,
    }
}

/// One alert for each pattern, however often it is computed.
fn mark(why: Broken, message: &MessageKey) -> String {
    let mut mark = Fields::new();
    mark.add("broken pattern");
    mark.add(match why {
        Broken::OpenTooLong => "open",
        Broken::Flapping { .. } => "flapping",
        Broken::ManyAtOnce { .. } => "many",
    });
    mark.add(&message.to_string());
    mark.finish()
}

/// "web-1 (192.0.2.14) http" names two objects.
fn named(incident: &Incident) -> impl Iterator<Item = OwnObject> {
    let name = &incident.stream.object;
    let (host, address) = match name.split_once(" (") {
        Some((host, address)) => (host, address.split(')').next()),
        None => (name.as_str(), None),
    };
    [Some(host), address]
        .into_iter()
        .flatten()
        .map(|value| OwnObject {
            kind: if value.parse::<std::net::IpAddr>().is_ok() {
                ObjectKind::Address
            } else {
                ObjectKind::Host
            },
            value: value.to_owned(),
        })
}
