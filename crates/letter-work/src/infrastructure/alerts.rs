//! `AlertBook`.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Alert, AlertBook, AlertId, AlertRequest, AlertSort, AlertState, CaseId, Party, PortError,
    TextKey,
};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use super::{
    columns::{Columns, PartyName, Time, Word},
    names::Names,
};
use crate::{error::WorkError, store::WorkStore};

const SELECT: &str = "SELECT id, mark, sort, cause, message, case_id, party, text, is_unconfirmed,
    is_from_stranger, state, requested_at, posted_at, repeated_at,
    (SELECT COUNT(*) FROM alert_messages WHERE alert = id) AS count FROM alerts";

/// "Once a day". A little less, so that a daily notice that comes some minutes
/// earlier than yesterday is not skipped.
const DAY: TimeDelta = TimeDelta::hours(20);

impl AlertBook for WorkStore {
    /// An alert that stands is only counted up for a day. One that was settled
    /// or opened before is due again for a new message, because nobody looks at
    /// it any more; for undecided notices and unconfirmed senders once a day at
    /// most. A confirmed or more urgent message is always announced after a
    /// weaker one.
    fn request(&self, at: DateTime<Utc>, request: &AlertRequest) -> Result<AlertId, PortError> {
        self.write(|work| {
            let standing = work
                .prepare_cached(&format!("{SELECT} WHERE mark = ?1"))?
                .query_row([&request.mark], read)
                .optional()?;
            let Some(standing) = standing else {
                return insert(work, at, request);
            };
            if !add_message(work, standing.id, request)? {
                return Ok(standing.id);
            }
            // Two causes with one mark: the more urgent way counts, and one
            // confirmed sender is enough.
            work.execute(
                "UPDATE alerts SET case_id = COALESCE(?2, case_id), sort = ?3,
                     is_unconfirmed = is_unconfirmed AND ?4,
                     is_from_stranger = is_from_stranger AND ?5
                 WHERE id = ?1",
                params![
                    standing.id.0,
                    request.case.map(|case| case.0),
                    Word(request.sort.min(standing.request.sort)),
                    request.is_unconfirmed,
                    request.is_from_stranger,
                ],
            )?;
            if is_due_again(&standing, request, at) {
                work.execute(
                    "UPDATE alerts SET state = ?2, requested_at = ?3, message = ?4,
                         cause = ?5, party = ?6, posted_at = NULL, repeated_at = NULL
                     WHERE id = ?1",
                    params![
                        standing.id.0,
                        Word(AlertState::Due),
                        Time(at),
                        request.message.to_string(),
                        Word(request.cause),
                        PartyName::text(&request.party),
                    ],
                )?;
            }
            Ok(standing.id)
        })
    }

    fn due(&self) -> Result<Vec<Alert>, PortError> {
        self.in_state(AlertState::Due)
    }

    fn unanswered(&self) -> Result<Vec<Alert>, PortError> {
        self.in_state(AlertState::Posted)
    }

    fn unconfirmed_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<Vec<Alert>, PortError> {
        self.read(|work| {
            alerts(
                work,
                "requested_at >= ?1 AND state <> ?2 AND (is_from_stranger = 1 OR sort <> ?4
                     OR is_unconfirmed = 1 AND party IN (SELECT value FROM json_each(?3)))",
                params![
                    Time(since),
                    Word(AlertState::Dropped),
                    Names(work).all_of(party)?,
                    Word(AlertSort::Digest)
                ],
            )
        })
    }

    fn of_case(&self, case: CaseId) -> Result<Vec<Alert>, PortError> {
        self.read(|work| alerts(work, "case_id = ?1", [case.0]))
    }

    fn posted(&self, id: AlertId, at: DateTime<Utc>) -> Result<(), PortError> {
        self.advance(
            id,
            "UPDATE alerts SET
                 repeated_at = CASE WHEN state = 'posted' AND posted_at <> ?2
                     THEN COALESCE(repeated_at, ?2) ELSE repeated_at END,
                 posted_at = COALESCE(posted_at, ?2),
                 state = CASE state WHEN 'due' THEN 'posted' ELSE state END
             WHERE id = ?1",
            params![id.0, Time(at)],
        )
    }

    fn opened(&self, id: AlertId) -> Result<(), PortError> {
        self.advance(
            id,
            "UPDATE alerts SET state = CASE WHEN state IN ('due', 'posted')
                 THEN 'opened' ELSE state END WHERE id = ?1",
            [id.0],
        )
    }

    fn dropped(&self, id: AlertId) -> Result<(), PortError> {
        self.advance(
            id,
            "UPDATE alerts SET state = CASE state WHEN 'due' THEN 'dropped' ELSE state END
             WHERE id = ?1",
            [id.0],
        )
    }
}

impl WorkStore {
    fn in_state(&self, state: AlertState) -> Result<Vec<Alert>, PortError> {
        self.read(|work| alerts(work, "state = ?1", [Word(state)]))
    }

    fn advance(&self, id: AlertId, sql: &str, values: impl Params) -> Result<(), PortError> {
        self.write(|work| match work.execute(sql, values)? {
            0 => Err(WorkError::NotFound(format!("alert {}", id.0))),
            _ => Ok(()),
        })
    }
}

fn is_due_again(standing: &Alert, request: &AlertRequest, at: DateTime<Utc>) -> bool {
    let is_stronger = request.sort < standing.request.sort
        || (standing.request.is_unconfirmed && !request.is_unconfirmed);
    let is_limited = standing.request.text.is_some() || request.is_unconfirmed;
    let is_another_day = at - standing.posted_at.unwrap_or(standing.requested_at) >= DAY;
    match standing.state {
        AlertState::Due => false,
        AlertState::Posted => is_stronger || is_another_day,
        AlertState::Opened => is_stronger || !is_limited || is_another_day,
        AlertState::Dropped => true,
    }
}

fn insert(
    work: &Connection,
    at: DateTime<Utc>,
    request: &AlertRequest,
) -> Result<AlertId, WorkError> {
    work.execute(
        "INSERT INTO alerts(mark, sort, cause, message, case_id, party, text, is_unconfirmed,
             is_from_stranger, state, requested_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            request.mark,
            Word(request.sort),
            Word(request.cause),
            request.message.to_string(),
            request.case.map(|case| case.0),
            PartyName::text(&request.party),
            request.text.as_ref().map(|text| &text.0),
            request.is_unconfirmed,
            request.is_from_stranger,
            Word(AlertState::Due),
            Time(at),
        ],
    )?;
    let id = AlertId(work.last_insert_rowid());
    add_message(work, id, request)?;
    Ok(id)
}

/// False when the alert stands for this message already.
fn add_message(work: &Connection, id: AlertId, request: &AlertRequest) -> Result<bool, WorkError> {
    let added = work.execute(
        "INSERT INTO alert_messages(alert, message) VALUES(?1, ?2) ON CONFLICT DO NOTHING",
        params![id.0, request.message.to_string()],
    )?;
    Ok(added > 0)
}

fn alerts(
    work: &Connection,
    condition: &str,
    values: impl Params,
) -> Result<Vec<Alert>, WorkError> {
    let mut statement = work.prepare_cached(&format!(
        "{SELECT} WHERE {condition} ORDER BY requested_at, id"
    ))?;
    let alerts = statement.query_map(values, read)?;
    Ok(alerts.collect::<Result<_, _>>()?)
}

fn read(row: &Row<'_>) -> rusqlite::Result<Alert> {
    Ok(Alert {
        id: AlertId(row.get("id")?),
        request: AlertRequest {
            sort: row.word("sort")?,
            cause: row.word("cause")?,
            message: row.key("message")?,
            case: row.get::<_, Option<i64>>("case_id")?.map(CaseId),
            party: row.party("party")?,
            mark: row.get("mark")?,
            text: row.get::<_, Option<String>>("text")?.map(TextKey),
            is_unconfirmed: row.get("is_unconfirmed")?,
            is_from_stranger: row.get("is_from_stranger")?,
        },
        state: row.word("state")?,
        count: row.count("count")?,
        requested_at: row.time("requested_at")?,
        posted_at: row.optional_time("posted_at")?,
        repeated_at: row.optional_time("repeated_at")?,
    })
}
