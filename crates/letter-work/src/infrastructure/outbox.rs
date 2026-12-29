//! `OutboxLog`.

use chrono::{DateTime, Utc};
use letter_core::{AccountId, PortError};
use letter_mail::{
    DraftId, Filing, NewOutgoing, OutboxLog, Outgoing, OutgoingId, OutgoingMail, OutgoingState,
    SendResult,
};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};

use super::columns::{Columns, Json, Time, Word};
use crate::{error::WorkError, store::WorkStore};

/// Everything but the source.
const COLUMNS: &str = "id, account, rfc_id, subject, sender, recipients, blind_copies, draft,
    follow_up, answers_case, state, send_after, added_at, ended_at, attempts, result, filing";
/// Leaves out what the user threw away. The entry waits for the draft, which may
/// come back, and goes with it.
const IN_SIGHT: &str = "NOT (state = 'unclear' AND draft IN
    (SELECT id FROM drafts WHERE discarded_at IS NOT NULL))";
const INTERRUPTED: &str = "Letter was closed while it was sending";

impl OutboxLog for WorkStore {
    fn add(&self, at: DateTime<Utc>, mail: &NewOutgoing) -> Result<OutgoingId, PortError> {
        self.write(|work| {
            let known: Option<(i64, OutgoingState, bool, Option<Json<SendResult>>)> = work
                .query_row(
                    "SELECT id, state, rfc_id = ?1, result FROM outbox
                     WHERE rfc_id = ?1 OR draft = ?2 ORDER BY rfc_id = ?1 DESC LIMIT 1",
                    params![mail.mail.rfc_id, mail.draft.map(|draft| draft.0)],
                    |row| Ok((row.get(0)?, row.word("state")?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;
            let is_free = |state| {
                is_certainly_here(state)
                    || (state == OutgoingState::Unclear && mail.replaces_unclear)
            };
            let replaced = match known {
                Some((id, state, false, result)) if is_free(state) => {
                    work.execute("DELETE FROM outbox WHERE id = ?1", [id])?;
                    Some((id, result))
                }
                Some((id, ..)) => return Ok(OutgoingId(id)),
                None => None,
            };
            let (id, result) = replaced.unzip();
            // The text before may have arrived, also when this one is taken back.
            let doubt = result
                .flatten()
                .filter(|Json(result)| matches!(result, SendResult::Unclear { .. }));
            insert(work, id, at, mail, doubt.as_ref())?;
            Ok(OutgoingId(id.unwrap_or(work.last_insert_rowid())))
        })
    }

    fn take(&self, now: DateTime<Utc>) -> Result<Option<Outgoing>, PortError> {
        self.write(|work| {
            work.prepare_cached(
                "UPDATE outbox SET state = 'asking' WHERE state = 'held' AND send_after < ?1",
            )?
            .execute([Time(now - NewOutgoing::LATEST)])?;
            Ok(work
                .prepare_cached(&format!(
                    "UPDATE outbox SET state = 'sending', attempts = attempts + 1, went_out = 0
                     WHERE id = (SELECT id FROM outbox WHERE state = 'held' AND send_after <= ?1
                                 ORDER BY send_after, id LIMIT 1)
                     RETURNING {COLUMNS}, raw"
                ))?
                .query_row([Time(now)], outgoing_from)
                .optional()?)
        })
    }

    fn depart(&self, id: OutgoingId) -> Result<(), PortError> {
        self.write(|work| {
            let depart = "UPDATE outbox SET went_out = 1 WHERE id = ?1 AND state = 'sending'";
            work.execute(depart, [id.0])?;
            Ok(())
        })
    }

    fn finish(
        &self,
        rfc_id: &str,
        at: DateTime<Utc>,
        result: &SendResult,
        retry_at: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let (state, send_after) = match result {
            SendResult::Accepted => (OutgoingState::Sent, None),
            SendResult::NotNow { .. } | SendResult::KeysLocked => {
                (OutgoingState::Held, Some(Time(retry_at)))
            }
            SendResult::Refused { .. } => (OutgoingState::Failed, None),
            SendResult::Unclear { .. } => (OutgoingState::Unclear, None),
        };
        let ended_at = send_after.is_none().then_some(Time(at));
        self.write(|work| {
            work.execute(
                "UPDATE outbox SET state = ?2, result = ?3, ended_at = ?4,
                     send_after = COALESCE(?5, send_after)
                 WHERE rfc_id = ?1 AND (state = 'sending' OR (?2 = 'sent' AND state <> 'sent'))",
                params![rfc_id, Word(state), Json(result), ended_at, send_after],
            )?;
            Ok(())
        })
    }

    fn recall(&self, id: OutgoingId) -> Result<Option<Outgoing>, PortError> {
        self.write(|work| {
            let sql = format!(
                "DELETE FROM outbox WHERE id = ?1 AND state NOT IN ('sending', 'sent')
                 RETURNING {COLUMNS}, raw"
            );
            Ok(work.query_row(&sql, [id.0], outgoing_from).optional()?)
        })
    }

    fn release(&self, id: OutgoingId, send_after: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE outbox SET state = 'held', send_after = ?2, ended_at = NULL
                 WHERE id = ?1 AND state NOT IN ('sending', 'sent')",
                params![id.0, Time(send_after)],
            )?;
            let is_known = work
                .prepare_cached("SELECT 1 FROM outbox WHERE id = ?1")?
                .exists([id.0])?;
            if is_known {
                return Ok(());
            }
            Err(WorkError::NotFound(format!("outgoing message {}", id.0)))
        })
    }

    fn after_restart(&self, now: DateTime<Utc>) -> Result<Vec<Outgoing>, PortError> {
        self.write(|work| {
            doubt(work, now, INTERRUPTED, "state = 'sending' AND went_out = 1")?;
            // It waited for its password, and nothing of it left.
            work.execute(
                "UPDATE outbox SET state = 'held' WHERE state = 'sending'",
                [],
            )?;
            work.execute(
                "UPDATE outbox SET state = 'asking' WHERE state = 'held' AND
                     (send_after < ?1 OR (attempts = 0 AND send_after - added_at <= ?2))",
                params![
                    Time(now - NewOutgoing::LATEST),
                    NewOutgoing::LONGEST_UNDO.num_milliseconds()
                ],
            )?;
            let wanted = format!("state IN ('asking', 'unclear', 'failed') AND {IN_SIGHT}");
            list(work, &format!("{wanted} ORDER BY id"), &[])
        })
    }

    fn filed(&self, id: OutgoingId, filing: Filing) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE outbox SET filing = ?2,
                     raw = CASE WHEN state = 'sent' AND ?2 <> 'waiting' THEN NULL ELSE raw END
                 WHERE id = ?1",
                params![id.0, Word(filing)],
            )?;
            Ok(())
        })
    }

    fn unfiled(&self) -> Result<Vec<Outgoing>, PortError> {
        self.read(|work| {
            let wanted = "state = 'sent' AND filing = 'waiting' ORDER BY id";
            list(work, wanted, &[])
        })
    }

    fn outgoing(&self, id: OutgoingId) -> Result<Option<Outgoing>, PortError> {
        self.read(|work| {
            let sql = format!("SELECT {COLUMNS}, raw FROM outbox WHERE id = ?1");
            Ok(work.query_row(&sql, [id.0], outgoing_from).optional()?)
        })
    }

    fn unsent(&self) -> Result<Vec<Outgoing>, PortError> {
        let wanted = format!("state <> 'sent' AND {IN_SIGHT} ORDER BY id");
        self.read(|work| list(work, &wanted, &[]))
    }

    fn sent_since(&self, since: DateTime<Utc>) -> Result<Vec<Outgoing>, PortError> {
        self.read(|work| {
            let wanted = "state = 'sent' AND ended_at >= ?1 ORDER BY ended_at DESC, id DESC";
            list(work, wanted, &[&Time(since)])
        })
    }

    fn next_at(&self) -> Result<Option<DateTime<Utc>>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached("SELECT MIN(send_after) AS next FROM outbox WHERE state = 'held'")?
                .query_row([], |row| row.optional_time("next"))?)
        })
    }
}

/// Nobody knows any more what became of these messages.
pub(super) fn doubt(
    work: &Connection,
    now: DateTime<Utc>,
    reason: &str,
    which: &str,
) -> Result<(), WorkError> {
    let result = SendResult::Unclear {
        reason: reason.to_owned(),
    };
    let sql =
        format!("UPDATE outbox SET state = 'unclear', ended_at = ?1, result = ?2 WHERE {which}");
    work.execute(&sql, params![Time(now), Json(result)])?;
    Ok(())
}

/// Whether nothing of the message can have reached a server.
fn is_certainly_here(state: OutgoingState) -> bool {
    use OutgoingState::{Asking, Failed, Held, Sending, Sent, Unclear};
    match state {
        Held | Asking | Failed => true,
        Sending | Sent | Unclear => false,
    }
}

fn insert(
    work: &Connection,
    id: Option<i64>,
    at: DateTime<Utc>,
    entry: &NewOutgoing,
    doubt: Option<&Json<SendResult>>,
) -> Result<(), WorkError> {
    let mail = &entry.mail;
    work.execute(
        "INSERT INTO outbox(id, account, rfc_id, subject, sender, recipients, blind_copies, draft,
             follow_up, answers_case, state, send_after, added_at, result, filing, raw)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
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
        ],
    )?;
    Ok(())
}

/// Entries without their sources.
fn list(work: &Connection, which: &str, values: &[&dyn ToSql]) -> Result<Vec<Outgoing>, WorkError> {
    let sql = format!("SELECT {COLUMNS}, NULL AS raw FROM outbox WHERE {which}");
    let mut statement = work.prepare_cached(&sql)?;
    let found = statement.query_map(values, outgoing_from)?;
    Ok(found.collect::<Result<_, _>>()?)
}

fn outgoing_from(row: &Row<'_>) -> rusqlite::Result<Outgoing> {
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
