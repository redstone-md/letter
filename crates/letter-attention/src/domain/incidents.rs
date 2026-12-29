//! When a pattern of troubles is broken (R6). Pure arithmetic over incidents;
//! what was told already is the business of the watch.

use std::collections::HashSet;

use chrono::{DateTime, TimeDelta, Utc};

use crate::model::incident::Incident;

/// "6 or more starts in 60 minutes."
const FLAPPING: usize = 6;
const FLAPPING_SPAN: TimeDelta = TimeDelta::minutes(60);
/// "Over 5 objects of one organisation in 10 minutes."
const MANY: usize = 5;
const MANY_SPAN: TimeDelta = TimeDelta::minutes(10);
/// "Usually 9 min" needs more than one or two examples.
const FEW: usize = 3;

/// The part of the last two hours that is needed to recognise what flaps now.
pub(crate) const FLAPPING_REACH: TimeDelta = TimeDelta::minutes(120);
/// Incidents that began this long before the oldest open one may belong to the
/// same event.
pub(crate) const MANY_REACH: TimeDelta = MANY_SPAN;

/// Troubles of one stream that follow each other so fast that they are one
/// event. The most in any hour that ends less than an hour ago.
///
/// `incidents` are those of one stream, the oldest first.
pub(crate) fn flapping(incidents: &[Incident], now: DateTime<Utc>) -> Option<&[Incident]> {
    let hour_from = |from: usize| {
        let start = incidents[from].started_at;
        let end = incidents.partition_point(|next| next.started_at - start <= FLAPPING_SPAN);
        &incidents[from..end]
    };
    (0..incidents.len())
        .map(hour_from)
        .filter(|hour| hour.len() >= FLAPPING)
        .filter(|hour| {
            hour.last()
                .is_some_and(|last| now - last.started_at <= FLAPPING_SPAN)
        })
        .max_by_key(|hour| hour.len())
}

/// Troubles of many things of one party that began together: every ten minutes
/// with more than five things, joined where they overlap.
///
/// `incidents` are those of one party, the oldest first.
pub(crate) fn at_once(incidents: &[Incident]) -> Vec<&[Incident]> {
    let mut events: Vec<std::ops::Range<usize>> = Vec::new();
    for from in 0..incidents.len() {
        let start = incidents[from].started_at;
        let end = incidents.partition_point(|next| next.started_at - start <= MANY_SPAN);
        if !is_many(objects(&incidents[from..end])) {
            continue;
        }
        match events.last_mut() {
            Some(last) if from < last.end => last.end = last.end.max(end),
            _ => events.push(from..end),
        }
    }
    events.into_iter().map(|event| &incidents[event]).collect()
}

pub(crate) fn is_many(objects: usize) -> bool {
    objects > MANY
}

/// How many different things are in trouble.
pub(crate) fn objects(incidents: &[Incident]) -> usize {
    let names: HashSet<&str> = incidents
        .iter()
        .map(|incident| incident.stream.object.as_str())
        .collect();
    names.len()
}

/// The median length of ended troubles; `None` for too few of them.
pub(crate) fn usual_length(ended: &[Incident]) -> Option<TimeDelta> {
    let mut lengths: Vec<TimeDelta> = ended
        .iter()
        .filter_map(|incident| Some(incident.ended_at? - incident.started_at))
        .collect();
    lengths.sort_unstable();
    (lengths.len() >= FEW).then(|| lengths[lengths.len() / 2])
}
