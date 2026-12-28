use std::sync::Mutex;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    CaseId, Incident, Incidents, MessageKey, Party, PortError, Raised, ServiceState, StateEvent,
    Stream, Topic,
};

/// Notices and told incidents in memory, with the promises of the port.
#[derive(Default)]
pub struct Notices {
    pub events: Mutex<Vec<StateEvent>>,
    limits: Mutex<Vec<(Stream, TimeDelta)>>,
    told: Mutex<Vec<Raised>>,
}

impl Notices {
    fn all(&self) -> Vec<Incident> {
        let events = self.events.lock().expect("events");
        let mut streams: Vec<&Stream> = Vec::new();
        for event in events.iter() {
            if !streams.contains(&&event.stream) {
                streams.push(&event.stream);
            }
        }
        let of_stream = |stream: &Stream| {
            let own = events.iter().filter(|event| event.stream == *stream);
            Incident::all_in(own.cloned().collect())
        };
        let mut all: Vec<Incident> = streams.into_iter().flat_map(of_stream).collect();
        all.sort_by_key(|incident| incident.started_at);
        all
    }
}

impl Incidents for Notices {
    fn note(&self, event: &StateEvent) -> Result<(), PortError> {
        self.forget(&event.message)?;
        self.events.lock().expect("events").push(event.clone());
        Ok(())
    }

    fn forget(&self, message: &MessageKey) -> Result<(), PortError> {
        let mut events = self.events.lock().expect("events");
        events.retain(|event| event.message != *message);
        Ok(())
    }

    fn open(&self) -> Result<Vec<Incident>, PortError> {
        let is_open = |incident: &Incident| incident.ended_at.is_none();
        Ok(self.all().into_iter().filter(is_open).collect())
    }

    fn ended(&self, stream: &Stream, limit: usize) -> Result<Vec<Incident>, PortError> {
        let is_wanted =
            |incident: &Incident| incident.ended_at.is_some() && incident.stream == *stream;
        let ended = self.all().into_iter().rev().filter(is_wanted);
        Ok(ended.take(limit).collect())
    }

    fn started_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<Vec<Incident>, PortError> {
        let is_wanted =
            |incident: &Incident| incident.stream.party == *party && incident.started_at >= since;
        Ok(self.all().into_iter().filter(is_wanted).collect())
    }

    fn parties_since(&self, since: DateTime<Utc>) -> Result<Vec<Party>, PortError> {
        let events = self.events.lock().expect("events");
        let mut parties: Vec<Party> = Vec::new();
        for event in events.iter().filter(|event| event.at >= since) {
            if event.state == ServiceState::Trouble && !parties.contains(&event.stream.party) {
                parties.push(event.stream.party.clone());
            }
        }
        Ok(parties)
    }

    fn tells_ends(&self, party: &Party, topic: Topic) -> Result<bool, PortError> {
        let events = self.events.lock().expect("events");
        Ok(events.iter().any(|event| {
            event.state == ServiceState::Normal
                && event.stream.party == *party
                && event.stream.topic == topic
        }))
    }

    fn limit(&self, stream: &Stream) -> Result<Option<TimeDelta>, PortError> {
        let limits = self.limits.lock().expect("limits");
        let found = limits.iter().find(|(known, _)| known == stream);
        Ok(found.map(|(_, limit)| *limit))
    }

    fn set_limit(&self, stream: &Stream, limit: Option<TimeDelta>) -> Result<(), PortError> {
        let mut limits = self.limits.lock().expect("limits");
        limits.retain(|(known, _)| known != stream);
        limits.extend(limit.map(|limit| (stream.clone(), limit)));
        Ok(())
    }

    fn raise(&self, _: DateTime<Utc>, raised: &Raised) -> Result<(), PortError> {
        let mut told = self.told.lock().expect("told");
        let mut raised = raised.clone();
        let is_known = |key: &MessageKey| told.iter().any(|told| told.incidents.contains(key));
        raised.incidents.retain(|key| !is_known(key));
        told.push(raised);
        Ok(())
    }

    fn told_in(&self, started_by: &MessageKey) -> Result<Option<CaseId>, PortError> {
        let told = self.told.lock().expect("told");
        let found = told.iter().find(|told| told.incidents.contains(started_by));
        Ok(found.map(|told| told.case))
    }

    fn told_by(&self, case: CaseId) -> Result<Option<Raised>, PortError> {
        let told = self.told.lock().expect("told");
        let of_case = told.iter().filter(|told| told.case == case);
        Ok(of_case.cloned().reduce(|mut first, next| {
            first.incidents.extend(next.incidents);
            first
        }))
    }
}
