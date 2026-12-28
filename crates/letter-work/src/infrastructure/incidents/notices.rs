//! Incidents computed from the table of notices, with no more rows than each
//! question needs: a monitor may have reported a thing ten thousand times.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{Incident, MessageKey, Party, ServiceState, StateEvent, Stream};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};

use super::owner;
use crate::{
    error::WorkError,
    infrastructure::{
        columns::{Columns, Json, Time, Word},
        names::Names,
    },
};

/// Notices of a stream that are read for each ended incident that is wanted.
const NOTICES_EACH: usize = 4;

const OF_STREAM: &str = "party IN (SELECT value FROM json_each(?1)) AND topic = ?2 AND object = ?3";

pub(super) struct Notices<'a>(pub &'a Connection);

/// The last notice of each kind.
#[derive(Default)]
struct Last {
    trouble: Option<DateTime<Utc>>,
    normal: Option<DateTime<Utc>>,
}

impl Notices<'_> {
    /// As it was noted, whoever owns the domain now.
    pub fn find(&self, message: &MessageKey) -> Result<Option<StateEvent>, WorkError> {
        Ok(self
            .0
            .prepare_cached("SELECT * FROM state_notices WHERE message = ?1")?
            .query_row([message.to_string()], read)
            .optional()?)
    }

    pub fn parties(&self, since: DateTime<Utc>) -> Result<Vec<Party>, WorkError> {
        let mut statement = self.0.prepare_cached(
            "SELECT DISTINCT party FROM state_notices WHERE at >= ?1 AND state = ?2",
        )?;
        let values = params![Time(since), Word(ServiceState::Trouble)];
        let parties = statement.query_map(values, |row| row.party("party"))?;
        Ok(parties.collect::<Result<_, _>>()?)
    }

    pub fn open(&self) -> Result<Vec<Incident>, WorkError> {
        let mut open = Vec::new();
        for (stream, last) in self.last()? {
            let Some(trouble) = last.trouble else {
                continue;
            };
            // Of two at the same moment the trouble is the later one, as in
            // `Incident::all_in`.
            if last.normal.is_some_and(|normal| normal > trouble) {
                continue;
            }
            let events = self.events(&stream, last.normal)?;
            open.extend(
                Incident::all_in(events)
                    .into_iter()
                    .filter(|incident| incident.ended_at.is_none()),
            );
        }
        sort(&mut open);
        Ok(open)
    }

    pub fn ended(&self, stream: &Stream, limit: usize) -> Result<Vec<Incident>, WorkError> {
        let mut page = limit.saturating_mul(NOTICES_EACH);
        loop {
            let since = self.newest(stream, page)?;
            let mut events = self.events(stream, since)?;
            if since.is_some() {
                // The first trouble may have begun before this page.
                let is_normal = |event: &StateEvent| event.state == ServiceState::Normal;
                let whole = events
                    .iter()
                    .position(is_normal)
                    .map_or(events.len(), |end| end + 1);
                events.drain(..whole);
            }
            let mut ended = Incident::all_in(events);
            ended.retain(|incident| incident.ended_at.is_some());
            if since.is_none() || ended.len() >= limit {
                ended.reverse();
                ended.truncate(limit);
                return Ok(ended);
            }
            page = page.saturating_mul(4);
        }
    }

    pub fn started_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<Vec<Incident>, WorkError> {
        let names = Names(self.0).all_of(party)?;
        let owner = owner(self.0, party)?;
        let mut streams: HashMap<Stream, Vec<StateEvent>> = HashMap::new();
        for mut event in self.all(
            "SELECT * FROM state_notices
             WHERE party IN (SELECT value FROM json_each(?1)) AND at >= ?2",
            params![names, Time(since)],
        )? {
            event.stream.party = owner.clone();
            let stream = event.stream.clone();
            streams.entry(stream).or_default().push(event);
        }
        let mut started = Vec::new();
        for (stream, mut events) in streams {
            // What began before goes on, so the next trouble is no start.
            events.extend(self.last_before(&stream, since)?);
            started.extend(
                Incident::all_in(events)
                    .into_iter()
                    .filter(|incident| incident.started_at >= since),
            );
        }
        sort(&mut started);
        Ok(started)
    }

    /// The case of an incident whose first notice was not the one that is now
    /// known as the first.
    pub fn told_later(&self, started_by: &MessageKey) -> Result<Option<i64>, WorkError> {
        let Some(first) = self.find(started_by)? else {
            return Ok(None);
        };
        let names = Names(self.0).all_of(&first.stream.party)?;
        let topic = Word(first.stream.topic);
        let end: Option<Time> = self
            .0
            .prepare_cached(&format!(
                "SELECT MIN(at) FROM state_notices WHERE {OF_STREAM} AND at > ?4 AND state = ?5"
            ))?
            .query_row(
                params![
                    names,
                    topic,
                    first.stream.object,
                    Time(first.at),
                    Word(ServiceState::Normal)
                ],
                |row| row.get(0),
            )?;
        Ok(self
            .0
            .prepare_cached(&format!(
                "SELECT case_id FROM state_notices JOIN incidents ON started_by = message
                 WHERE {OF_STREAM} AND at >= ?4 AND (?5 IS NULL OR at < ?5) AND state = ?6
                 ORDER BY at LIMIT 1"
            ))?
            .query_row(
                params![
                    names,
                    topic,
                    first.stream.object,
                    Time(first.at),
                    end,
                    Word(ServiceState::Trouble)
                ],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn last(&self) -> Result<HashMap<Stream, Last>, WorkError> {
        let mut statement = self.0.prepare_cached(
            "SELECT party, topic, object, state, MAX(at) AS at FROM state_notices
             GROUP BY party, topic, object, state",
        )?;
        let mut rows = statement.query([])?;
        let mut owners: HashMap<Party, Party> = HashMap::new();
        let mut streams: HashMap<Stream, Last> = HashMap::new();
        while let Some(row) = rows.next()? {
            let party = row.party("party")?;
            if !owners.contains_key(&party) {
                owners.insert(party.clone(), owner(self.0, &party)?);
            }
            let stream = Stream {
                party: owners.get(&party).cloned().unwrap_or(party),
                topic: row.word("topic")?,
                object: row.get("object")?,
            };
            let at = Some(row.time("at")?);
            let last = streams.entry(stream).or_default();
            match row.word("state")? {
                ServiceState::Trouble => last.trouble = last.trouble.max(at),
                ServiceState::Normal => last.normal = last.normal.max(at),
            }
        }
        Ok(streams)
    }

    /// The moment from which on a stream has at least this many notices; `None`
    /// when it has fewer. Asked name by name, because only then the index gives
    /// the order.
    fn newest(&self, stream: &Stream, count: usize) -> Result<Option<DateTime<Utc>>, WorkError> {
        let Json(names) = Names(self.0).all_of(&stream.party)?;
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let mut statement = self.0.prepare_cached(
            "SELECT at FROM state_notices WHERE party = ?1 AND topic = ?2 AND object = ?3
             ORDER BY at DESC LIMIT 1 OFFSET ?4",
        )?;
        let mut newest = None;
        for name in names {
            let at = statement
                .query_row(
                    params![name, Word(stream.topic), stream.object, count],
                    |row| row.time("at"),
                )
                .optional()?;
            newest = newest.max(at);
        }
        Ok(newest)
    }

    fn last_before(
        &self,
        stream: &Stream,
        at: DateTime<Utc>,
    ) -> Result<Vec<StateEvent>, WorkError> {
        let names = Names(self.0).all_of(&stream.party)?;
        let last: Option<Time> = self
            .0
            .prepare_cached(&format!(
                "SELECT MAX(at) FROM state_notices WHERE {OF_STREAM} AND at < ?4"
            ))?
            .query_row(
                params![names, Word(stream.topic), stream.object, Time(at)],
                |row| row.get(0),
            )?;
        let Some(Time(last)) = last else {
            return Ok(Vec::new());
        };
        let mut events = self.events(stream, Some(last))?;
        events.retain(|event| event.at < at);
        Ok(events)
    }

    /// The notices of a stream under all its names, the oldest first.
    fn events(
        &self,
        stream: &Stream,
        since: Option<DateTime<Utc>>,
    ) -> Result<Vec<StateEvent>, WorkError> {
        let names = Names(self.0).all_of(&stream.party)?;
        let since = since.map_or(i64::MIN, |since| since.timestamp_millis());
        let mut events = self.all(
            &format!(
                "SELECT * FROM state_notices WHERE {OF_STREAM} AND at >= ?4
                 ORDER BY at, state = 'trouble', message"
            ),
            params![names, Word(stream.topic), stream.object, since],
        )?;
        for event in &mut events {
            event.stream = stream.clone();
        }
        Ok(events)
    }

    fn all(&self, sql: &str, values: &[&dyn ToSql]) -> Result<Vec<StateEvent>, WorkError> {
        let mut statement = self.0.prepare_cached(sql)?;
        let events = statement.query_map(values, read)?;
        Ok(events.collect::<Result<_, _>>()?)
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<StateEvent> {
    Ok(StateEvent {
        message: row.key("message")?,
        stream: Stream {
            party: row.party("party")?,
            topic: row.word("topic")?,
            object: row.get("object")?,
        },
        state: row.word("state")?,
        at: row.time("at")?,
        who: row.get("who")?,
        title: row.get("title")?,
    })
}

fn sort(incidents: &mut [Incident]) {
    incidents.sort_by(|one, other| {
        let order = |incident: &Incident| (incident.started_at, incident.started_by.clone());
        order(one).cmp(&order(other))
    });
}
