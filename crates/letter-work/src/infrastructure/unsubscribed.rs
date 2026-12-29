//! `UnsubscribeLog`.

use chrono::{DateTime, Utc};
use letter_core::{AccountId, PortError};
use letter_mail::{
    NewUnsubscribe, Newsletter, Unsubscribe, UnsubscribeId, UnsubscribeLog, UnsubscribeResult,
    UnsubscribeState,
};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use super::columns::{Columns, Json, Time, Word};
use crate::{error::WorkError, store::WorkStore};

const SELECT: &str = "SELECT id, account, newsletter, sender, message, marks, state, send_after,
    added_at, ended_at, attempts, result, wrote_again_at FROM unsubscribed";
const INTERRUPTED: &str = "Letter was closed while the request was on its way";

impl UnsubscribeLog for WorkStore {
    fn wish(&self, at: DateTime<Utc>, wish: &NewUnsubscribe) -> Result<UnsubscribeId, PortError> {
        self.write(|work| {
            work.execute(
                "INSERT INTO unsubscribed(account, newsletter, sender, message, marks, state,
                     send_after, added_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(account, newsletter) DO NOTHING",
                params![
                    wish.newsletter.account.as_str(),
                    wish.newsletter.name,
                    wish.sender,
                    wish.message.to_string(),
                    Json(&wish.marks),
                    Word(UnsubscribeState::Held),
                    Time(wish.send_after),
                    Time(at),
                ],
            )?;
            let id = work.query_row(
                "SELECT id FROM unsubscribed WHERE account = ?1 AND newsletter = ?2",
                [wish.newsletter.account.as_str(), &wish.newsletter.name],
                |row| row.get(0),
            )?;
            Ok(UnsubscribeId(id))
        })
    }

    fn due(&self, now: DateTime<Utc>) -> Result<Vec<Unsubscribe>, PortError> {
        self.read(|work| {
            let which = "WHERE state = 'held' AND send_after <= ?1 ORDER BY send_after, id";
            list(work, which, [Time(now)])
        })
    }

    fn next_due(&self) -> Result<Option<DateTime<Utc>>, PortError> {
        self.read(|work| {
            let next = "SELECT MIN(send_after) AS next FROM unsubscribed WHERE state = 'held'";
            Ok(work.query_row(next, [], |row| row.optional_time("next"))?)
        })
    }

    fn begin(&self, id: UnsubscribeId) -> Result<bool, PortError> {
        self.write(|work| {
            let begin =
                "UPDATE unsubscribed SET state = 'working' WHERE id = ?1 AND state = 'held'";
            Ok(work.execute(begin, [id.0])? > 0)
        })
    }

    fn put_off(
        &self,
        id: UnsubscribeId,
        until: DateTime<Utc>,
        result: &UnsubscribeResult,
    ) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE unsubscribed SET state = 'held', send_after = ?2, result = ?3,
                     attempts = attempts + 1
                 WHERE id = ?1 AND state IN ('held', 'working')",
                params![id.0, Time(until), Json(result)],
            )?;
            Ok(())
        })
    }

    fn end(
        &self,
        id: UnsubscribeId,
        at: DateTime<Utc>,
        result: &UnsubscribeResult,
    ) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE unsubscribed SET state = 'ended', ended_at = ?2, result = ?3,
                     attempts = attempts + 1
                 WHERE id = ?1 AND state <> 'ended'",
                params![id.0, Time(at), Json(result)],
            )?;
            Ok(())
        })
    }

    fn take_back(&self, id: UnsubscribeId) -> Result<bool, PortError> {
        self.write(|work| {
            let forget = "DELETE FROM unsubscribed WHERE id = ?1 AND state IN ('held', 'asking')";
            Ok(work.execute(forget, [id.0])? > 0)
        })
    }

    fn confirm(&self, id: UnsubscribeId, send_after: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE unsubscribed SET state = 'held', send_after = ?2
                 WHERE id = ?1 AND state = 'asking'",
                params![id.0, Time(send_after)],
            )?;
            Ok(())
        })
    }

    fn restarted(&self, now: DateTime<Utc>) -> Result<Vec<Unsubscribe>, PortError> {
        self.write(|work| {
            leave_unclear(work, now, INTERRUPTED)?;
            // One that was tried is past its undo time and waits for a network.
            work.execute(
                "UPDATE unsubscribed SET state = 'asking' WHERE state = 'held' AND attempts = 0",
                [],
            )?;
            list(work, "WHERE state = 'asking' ORDER BY id", [])
        })
    }

    fn wishes(&self) -> Result<Vec<Unsubscribe>, PortError> {
        self.read(|work| list(work, "ORDER BY added_at DESC, id DESC", []))
    }

    fn wish_about(&self, newsletter: &Newsletter) -> Result<Option<Unsubscribe>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached(&format!("{SELECT} WHERE account = ?1 AND newsletter = ?2"))?
                .query_row([newsletter.account.as_str(), &newsletter.name], wish_from)
                .optional()?)
        })
    }

    fn wrote_again(&self, id: UnsubscribeId, at: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE unsubscribed SET wrote_again_at = COALESCE(wrote_again_at, ?2)
                 WHERE id = ?1",
                params![id.0, Time(at)],
            )?;
            Ok(())
        })
    }

    fn forget(&self, newsletter: &Newsletter) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "DELETE FROM unsubscribed
                 WHERE account = ?1 AND newsletter = ?2 AND state = 'ended'",
                [newsletter.account.as_str(), &newsletter.name],
            )?;
            Ok(())
        })
    }
}

/// Nobody knows whether these requests arrived, so none goes out again.
pub(super) fn leave_unclear(
    work: &Connection,
    now: DateTime<Utc>,
    reason: &str,
) -> Result<(), WorkError> {
    let result = UnsubscribeResult::Unclear {
        reason: reason.to_owned(),
    };
    work.execute(
        "UPDATE unsubscribed SET state = 'ended', ended_at = ?1, result = ?2
         WHERE state = 'working'",
        params![Time(now), Json(result)],
    )?;
    Ok(())
}

fn list(
    work: &Connection,
    which: &str,
    values: impl Params,
) -> Result<Vec<Unsubscribe>, WorkError> {
    let mut statement = work.prepare_cached(&format!("{SELECT} {which}"))?;
    let found = statement.query_map(values, wish_from)?;
    Ok(found.collect::<Result<_, _>>()?)
}

fn wish_from(row: &Row<'_>) -> rusqlite::Result<Unsubscribe> {
    let Json(marks) = row.get("marks")?;
    let result: Option<Json<UnsubscribeResult>> = row.get("result")?;
    Ok(Unsubscribe {
        id: UnsubscribeId(row.get("id")?),
        content: NewUnsubscribe {
            newsletter: Newsletter {
                account: AccountId::from_address(&row.get::<_, String>("account")?),
                name: row.get("newsletter")?,
            },
            sender: row.get("sender")?,
            message: row.key("message")?,
            marks,
            send_after: row.time("send_after")?,
        },
        state: row.word("state")?,
        added_at: row.time("added_at")?,
        ended_at: row.optional_time("ended_at")?,
        attempts: row.count("attempts")?,
        result: result.map(|Json(result)| result),
        wrote_again_at: row.optional_time("wrote_again_at")?,
    })
}
