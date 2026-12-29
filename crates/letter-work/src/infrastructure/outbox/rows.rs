//! A message on its way out as a row of the table.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use letter_core::AccountId;
use letter_mail::{
    DraftId, Filing, NewOutgoing, Outgoing, OutgoingId, OutgoingMail, OutgoingState, SendPlan,
    SendResult,
};
use rusqlite::{Connection, Row, ToSql, params};

use crate::{
    error::WorkError,
    infrastructure::columns::{Columns, Json, Time, Word},
};

/// Everything but the source.
pub(super) const COLUMNS: &str = "id, account, rfc_id, subject, sender, recipients, blind_copies, draft,
    follow_up, answers_case, state, send_after, planned_at, planned_zone, added_at, ended_at, attempts,
    result, filing";

pub(super) fn insert(
    work: &Connection,
    id: Option<i64>,
    at: DateTime<Utc>,
    entry: &NewOutgoing,
    doubt: Option<&Json<SendResult>>,
) -> Result<(), WorkError> {
    let mail = &entry.mail;
    work.execute(
        "INSERT INTO outbox(id, account, rfc_id, subject, sender, recipients, blind_copies, draft,
             follow_up, answers_case, state, send_after, added_at, result, filing, raw,
             planned_at, planned_zone)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            id,
            entry.account.as_str(),
            mail.rfc_id,
            mail.subject,
            mail.sender,
            Json(&mail.recipients),
            Json(&mail.blind_copies),
            entry.draft.map(|draft| draft.0),
            entry.follow_up,
            entry.answers_case,
            Word(OutgoingState::Held),
            Time(entry.send_after),
            Time(at),
            doubt,
            Word(Filing::Waiting),
            mail.raw,
            entry.plan.map(|plan| Time(plan.at)),
            entry.plan.map(|plan| plan.time_zone.name()),
        ],
    )?;
    Ok(())
}

/// Entries without their sources.
pub(super) fn list(
    work: &Connection,
    which: &str,
    values: &[&dyn ToSql],
) -> Result<Vec<Outgoing>, WorkError> {
    let sql = format!("SELECT {COLUMNS}, NULL AS raw FROM outbox WHERE {which}");
    let mut statement = work.prepare_cached(&sql)?;
    let found = statement.query_map(values, outgoing_from)?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// The plan of a row with `planned_at` and `planned_zone`.
pub(in crate::infrastructure) fn plan_from(row: &Row<'_>) -> rusqlite::Result<Option<SendPlan>> {
    let zone: Option<String> = row.get("planned_zone")?;
    Ok(row.optional_time("planned_at")?.map(|at| SendPlan {
        at,
        // The moment itself is stored in UTC; an unknown zone only changes how
        // it is shown.
        time_zone: zone.and_then(|it| it.parse().ok()).unwrap_or(Tz::UTC),
    }))
}

pub(super) fn outgoing_from(row: &Row<'_>) -> rusqlite::Result<Outgoing> {
    let Json(recipients) = row.get("recipients")?;
    let Json(blind_copies) = row.get("blind_copies")?;
    let result: Option<Json<SendResult>> = row.get("result")?;
    let raw: Option<Vec<u8>> = row.get("raw")?;
    Ok(Outgoing {
        id: OutgoingId(row.get("id")?),
        content: NewOutgoing {
            account: AccountId::from_address(&row.get::<_, String>("account")?),
            mail: OutgoingMail {
                rfc_id: row.get("rfc_id")?,
                subject: row.get("subject")?,
                sender: row.get("sender")?,
                recipients,
                blind_copies,
                raw: raw.unwrap_or_default(),
            },
            draft: row.get::<_, Option<i64>>("draft")?.map(DraftId),
            send_after: row.time("send_after")?,
            plan: plan_from(row)?,
            follow_up: row.get("follow_up")?,
            answers_case: row.get("answers_case")?,
            replaces_unclear: false,
        },
        state: row.word("state")?,
        added_at: row.time("added_at")?,
        ended_at: row.optional_time("ended_at")?,
        attempts: row.count("attempts")?,
        result: result.map(|Json(result)| result),
        filing: row.word("filing")?,
    })
}
