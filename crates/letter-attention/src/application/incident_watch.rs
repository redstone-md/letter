//! Notes what notices say and tells of troubles that do not end (R6).

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{MessageKey, PortError};

mod hearing;
mod pattern;
mod telling;

pub use pattern::BrokenPattern;

use crate::{
    domain::incidents as rules,
    model::{
        incident::{Broken, Incident, Raised, Stream, Topic},
        parties::Party,
    },
    ports::incidents::Incidents,
};

/// Ended troubles that tell how long one usually takes.
const LAST_ENDED: usize = 20;
/// Older ones ended without a mail that Letter understood, or nobody cares any
/// more. Without this bound the first reading of an old mailbox would open a
/// case for every server that was ever switched off.
const FORGOTTEN: TimeDelta = TimeDelta::days(30);

/// Who reports good checks as well.
type Watched = HashMap<Party, bool>;

/// Watches the troubles that notices report. Quiet mail of this kind is only
/// safe because of it.
pub struct IncidentWatch {
    incidents: Arc<dyn Incidents>,
}

impl IncidentWatch {
    pub fn new(incidents: Arc<dyn Incidents>) -> Self {
        Self { incidents }
    }

    /// Everything that is broken and not told yet, the most telling form first:
    /// many things at once, one that flaps, one that is open for too long. Each
    /// trouble is in one of them at most.
    ///
    /// The program hands each to `tell`; until then the same pattern comes
    /// back. A pattern that grows comes back as well, with the message it
    /// had, so that its case is completed and nothing is told twice.
    ///
    /// Call it once a minute, and only after new mail was read: an end that
    /// waits on the server is not known here.
    pub fn check(&self, now: DateTime<Utc>) -> Result<Vec<BrokenPattern>, PortError> {
        let mut watched = Watched::new();
        let untold = self.untold(now, &mut watched)?;
        let oldest = self.horizons(&untold, now)?;
        let mut broken = Vec::new();
        for (party, from) in oldest {
            let mut recent = Vec::new();
            for incident in self.incidents.started_since(&party, from)? {
                if incident.started_at <= now && self.is_watched(&incident, &mut watched)? {
                    recent.push(incident);
                }
            }
            self.many_at_once(&recent, &mut broken)?;
            self.flapping(recent, now, &mut broken)?;
        }
        let covered: HashSet<MessageKey> = broken
            .iter()
            .flat_map(|pattern: &BrokenPattern| pattern.incidents.iter().cloned())
            .collect();
        for incident in &untold {
            if !covered.contains(&incident.started_by) {
                broken.extend(self.open_too_long(incident, now)?);
            }
        }
        broken.sort_by(|one, other| one.message.cmp(&other.message));
        Ok(broken)
    }

    /// From when on the troubles of each party are looked at.
    fn horizons(
        &self,
        untold: &[Incident],
        now: DateTime<Utc>,
    ) -> Result<HashMap<Party, DateTime<Utc>>, PortError> {
        let of_open = untold.iter().map(|incident| {
            let from = incident.started_at - rules::MANY_REACH;
            (incident.stream.party.clone(), from)
        });
        let flapping_from = now - rules::FLAPPING_REACH;
        let recent = self.incidents.parties_since(flapping_from)?;
        let of_recent = recent.into_iter().map(|party| (party, flapping_from));
        let mut horizons = HashMap::new();
        for (party, from) in of_open.chain(of_recent) {
            let horizon = horizons.entry(party).or_insert(from);
            *horizon = from.min(*horizon);
        }
        Ok(horizons)
    }

    /// Open troubles that are watched and of which nobody was told.
    fn untold(
        &self,
        now: DateTime<Utc>,
        watched: &mut Watched,
    ) -> Result<Vec<Incident>, PortError> {
        let mut untold = Vec::new();
        for incident in self.incidents.open()? {
            let is_present = incident.started_at <= now && now - incident.started_at <= FORGOTTEN;
            if is_present
                && self.is_watched(&incident, watched)?
                && self.incidents.told_in(&incident.started_by)?.is_none()
            {
                untold.push(incident);
            }
        }
        Ok(untold)
    }

    /// Many programs report a failed build and never a good one. An attack or a
    /// dead server is worth a case from anybody.
    ///
    /// Asked once for each sender: one that never tells an end may have
    /// thousands of open failures.
    fn is_watched(&self, incident: &Incident, watched: &mut Watched) -> Result<bool, PortError> {
        let party = &incident.stream.party;
        if incident.stream.topic != Topic::Check {
            return Ok(true);
        }
        if let Some(known) = watched.get(party) {
            return Ok(*known);
        }
        let tells_ends = self.incidents.tells_ends(party, Topic::Check)?;
        watched.insert(party.clone(), tells_ends);
        Ok(tells_ends)
    }

    fn many_at_once(
        &self,
        recent: &[Incident],
        broken: &mut Vec<BrokenPattern>,
    ) -> Result<(), PortError> {
        for event in rules::at_once(recent) {
            let (untold, mut standing) =
                self.told(event, |why| matches!(why, Broken::ManyAtOnce { .. }))?;
            if untold.iter().all(|incident| incident.ended_at.is_some()) {
                continue;
            }
            // An event that was over has ended with its case.
            if let Some(raised) = &standing
                && !self.is_any_open(raised.case)?
            {
                standing = None;
            }
            let objects = match &standing {
                Some(_) => rules::objects(event),
                None => rules::objects(&untold),
            };
            if standing.is_none() && !rules::is_many(objects) {
                continue;
            }
            let why = Broken::ManyAtOnce {
                objects: count(objects),
            };
            broken.extend(BrokenPattern::new(why, &untold, standing.as_ref(), None));
        }
        Ok(())
    }

    /// The last start may still be open. It is left out: if it stays open, that
    /// is news which the flapping does not tell.
    fn flapping(
        &self,
        recent: Vec<Incident>,
        now: DateTime<Utc>,
        broken: &mut Vec<BrokenPattern>,
    ) -> Result<(), PortError> {
        let mut streams: HashMap<Stream, Vec<Incident>> = HashMap::new();
        for incident in recent {
            let stream = incident.stream.clone();
            streams.entry(stream).or_default().push(incident);
        }
        for incidents in streams.values() {
            let Some(hour) = rules::flapping(incidents, now) else {
                continue;
            };
            let (mut untold, standing) =
                self.told(hour, |why| matches!(why, Broken::Flapping { .. }))?;
            untold.retain(|incident| {
                let is_covered =
                    |pattern: &BrokenPattern| pattern.incidents.contains(&incident.started_by);
                incident.ended_at.is_some() && !broken.iter().any(is_covered)
            });
            let why = Broken::Flapping {
                starts: count(hour.len()),
            };
            broken.extend(BrokenPattern::new(why, &untold, standing.as_ref(), None));
        }
        Ok(())
    }

    fn open_too_long(
        &self,
        incident: &Incident,
        now: DateTime<Utc>,
    ) -> Result<Option<BrokenPattern>, PortError> {
        let open_for = now - incident.started_at;
        let limit = self.incidents.limit(&incident.stream)?;
        if open_for <= limit.unwrap_or(Incident::LIMIT) {
            return Ok(None);
        }
        let ended = self.incidents.ended(&incident.stream, LAST_ENDED)?;
        let length = Some((open_for, rules::usual_length(&ended)));
        let alone = std::slice::from_ref(incident);
        Ok(BrokenPattern::new(Broken::OpenTooLong, alone, None, length))
    }

    /// Those of an event that nobody was told of, and what a case of the same
    /// kind tells of the others.
    fn told(
        &self,
        event: &[Incident],
        is_same: impl Fn(Broken) -> bool,
    ) -> Result<(Vec<Incident>, Option<Raised>), PortError> {
        let mut untold = Vec::new();
        let mut standing: Option<Raised> = None;
        for incident in event {
            let Some(case) = self.incidents.told_in(&incident.started_by)? else {
                untold.push(incident.clone());
                continue;
            };
            if standing.as_ref().is_none_or(|raised| raised.case != case) {
                let raised = self.incidents.told_by(case)?;
                standing = raised.filter(|raised| is_same(raised.why)).or(standing);
            }
        }
        Ok((untold, standing))
    }
}

fn count(things: usize) -> u32 {
    u32::try_from(things).unwrap_or(u32::MAX)
}
