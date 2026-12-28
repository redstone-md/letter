//! Notices that report a state, and troubles that were told: `Incidents`.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    CaseId, Incident, Incidents, MessageKey, OrganisationId, Party, PortError, Raised,
    ServiceState, StateEvent, Stream, Topic,
};
use rusqlite::{Connection, OptionalExtension, params};

mod notices;

use self::notices::Notices;
use super::{
    columns::{Columns, Json, PartyName, Time, Word},
    names::Names,
};
use crate::{error::WorkError, store::WorkStore};

impl Incidents for WorkStore {
    fn note(&self, event: &StateEvent) -> Result<(), PortError> {
        // All mail is read again after a change of the rules. A write that
        // changes nothing would still wait for the disk.
        let noted = self.read(|work| Notices(work).find(&event.message))?;
        if noted.as_ref() == Some(event) {
            return Ok(());
        }
        self.write(|work| {
            work.prepare_cached(
                "INSERT OR REPLACE INTO state_notices(
                   message, party, topic, object, state, at, who, title)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?
            .execute(params![
                event.message.to_string(),
                PartyName::text(&event.stream.party),
                Word(event.stream.topic),
                event.stream.object,
                Word(event.state),
                Time(event.at),
                event.who,
                event.title,
            ])?;
            Ok(())
        })
    }

    fn forget(&self, message: &MessageKey) -> Result<(), PortError> {
        // Asked for nearly every mail, because hardly one reports a state.
        if self.read(|work| Notices(work).find(message))?.is_none() {
            return Ok(());
        }
        self.write(|work| {
            work.execute(
                "DELETE FROM state_notices WHERE message = ?1",
                [message.to_string()],
            )?;
            Ok(())
        })
    }

    fn open(&self) -> Result<Vec<Incident>, PortError> {
        self.read(|work| Notices(work).open())
    }

    fn ended(&self, stream: &Stream, limit: usize) -> Result<Vec<Incident>, PortError> {
        self.read(|work| Notices(work).ended(stream, limit))
    }

    fn started_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<Vec<Incident>, PortError> {
        self.read(|work| Notices(work).started_since(party, since))
    }

    fn parties_since(&self, since: DateTime<Utc>) -> Result<Vec<Party>, PortError> {
        self.read(|work| {
            let mut parties = Vec::new();
            for party in Notices(work).parties(since)? {
                let party = owner(work, &party)?;
                if !parties.contains(&party) {
                    parties.push(party);
                }
            }
            Ok(parties)
        })
    }

    fn tells_ends(&self, party: &Party, topic: Topic) -> Result<bool, PortError> {
        self.read(|work| {
            let names = Names(work).all_of(party)?;
            Ok(work
                .prepare_cached(
                    "SELECT EXISTS(SELECT 1 FROM state_notices
                     WHERE party IN (SELECT value FROM json_each(?1)) AND topic = ?2
                       AND state = ?3)",
                )?
                .query_row(
                    params![names, Word(topic), Word(ServiceState::Normal)],
                    |row| row.get(0),
                )?)
        })
    }

    fn limit(&self, stream: &Stream) -> Result<Option<TimeDelta>, PortError> {
        self.read(|work| {
            let names = Names(work).all_of(&stream.party)?;
            // Domains that were joined later may each have one.
            let minutes: Option<i64> = work
                .prepare_cached(
                    "SELECT MIN(minutes) FROM incident_limits
                     WHERE party IN (SELECT value FROM json_each(?1))
                       AND topic = ?2 AND object = ?3",
                )?
                .query_row(params![names, Word(stream.topic), stream.object], |row| {
                    row.get(0)
                })?;
            Ok(minutes.and_then(TimeDelta::try_minutes))
        })
    }

    fn set_limit(&self, stream: &Stream, limit: Option<TimeDelta>) -> Result<(), PortError> {
        self.write(|work| {
            let names = Names(work).all_of(&stream.party)?;
            work.execute(
                "DELETE FROM incident_limits
                 WHERE party IN (SELECT value FROM json_each(?1)) AND topic = ?2 AND object = ?3",
                params![names, Word(stream.topic), stream.object],
            )?;
            if let Some(limit) = limit {
                work.execute(
                    "INSERT INTO incident_limits(party, topic, object, minutes)
                     VALUES(?1, ?2, ?3, ?4)",
                    params![
                        Names(work).owner(&stream.party)?,
                        Word(stream.topic),
                        stream.object,
                        limit.num_minutes().max(1),
                    ],
                )?;
            }
            Ok(())
        })
    }

    fn raise(&self, at: DateTime<Utc>, raised: &Raised) -> Result<(), PortError> {
        self.write(|work| {
            let mut statement = work.prepare_cached(
                "INSERT INTO incidents(started_by, case_id, why, told_at)
                 VALUES(?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
            )?;
            for started_by in &raised.incidents {
                statement.execute(params![
                    started_by.to_string(),
                    raised.case.0,
                    Json(raised.why),
                    Time(at),
                ])?;
            }
            Ok(())
        })
    }

    fn told_in(&self, started_by: &MessageKey) -> Result<Option<CaseId>, PortError> {
        self.read(|work| {
            let told: Option<i64> = work
                .prepare_cached("SELECT case_id FROM incidents WHERE started_by = ?1")?
                .query_row([started_by.to_string()], |row| row.get(0))
                .optional()?;
            let told = match told {
                Some(case) => Some(case),
                None => Notices(work).told_later(started_by)?,
            };
            Ok(told.map(CaseId))
        })
    }

    fn told_by(&self, case: CaseId) -> Result<Option<Raised>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT started_by, why FROM incidents
                 LEFT JOIN state_notices ON message = started_by
                 WHERE case_id = ?1 ORDER BY told_at, at, started_by",
            )?;
            let mut rows = statement.query([case.0])?;
            let mut told: Option<Raised> = None;
            while let Some(row) = rows.next()? {
                let started_by = row.key("started_by")?;
                match &mut told {
                    Some(told) => told.incidents.push(started_by),
                    None => {
                        let Json(why) = row.get("why")?;
                        told = Some(Raised {
                            why,
                            incidents: vec![started_by],
                            case,
                        });
                    }
                }
            }
            Ok(told)
        })
    }
}

/// Notices since a moment under the names their senders have now.
pub(super) fn owned_notices(
    work: &Connection,
    since: DateTime<Utc>,
    limit: i64,
) -> Result<Vec<StateEvent>, WorkError> {
    let mut events = Notices(work).since(since, limit)?;
    let mut owners: HashMap<Party, Party> = HashMap::new();
    for event in &mut events {
        let party = &mut event.stream.party;
        if !owners.contains_key(party) {
            owners.insert(party.clone(), owner(work, party)?);
        }
        if let Some(owner) = owners.get(party) {
            *party = owner.clone();
        }
    }
    Ok(events)
}

/// The organisation that a party belongs to now.
fn owner(work: &Connection, party: &Party) -> Result<Party, WorkError> {
    Ok(match party {
        Party::Organisation(_) => {
            let owner = Names(work).owner(party)?;
            Party::Organisation(OrganisationId::new(owner.trim_start_matches("o:")))
        }
        Party::Person(_) => party.clone(),
    })
}
