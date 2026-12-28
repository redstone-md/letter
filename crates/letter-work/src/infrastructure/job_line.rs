//! Which step is next, and which ones may still leave the line.

use chrono::{DateTime, Utc};
use letter_core::AccountId;
use letter_mail::Step;
use rusqlite::{Connection, OptionalExtension, params};

use super::columns::Time;

/// Whether a step never left the computer, and no newer job builds on it. That
/// one would look for the message where this step was to bring it.
/// A prepared step never goes out, whatever stands behind it.
pub(super) const CANCELLABLE: &str = "(state = 'prepared' OR
    attempts = 0 AND state IN ('waiting', 'done') AND NOT EXISTS (
        SELECT 1 FROM step_items mine
        CROSS JOIN step_items other ON other.message = mine.message AND other.step > mine.step
        CROSS JOIN steps s ON s.id = other.step
        WHERE mine.step = steps.id AND other.outcome = 'waiting'
            AND s.job <> steps.job AND s.state IN ('waiting', 'sent')))";

/// Steps of jobs that the user did not stop.
const GOES: &str = "job NOT IN (SELECT id FROM jobs WHERE is_paused = 1)";

/// The first step in line that nothing older holds up. When an older step has
/// a message in common with it, that one goes first: the last change of the
/// user has to be the last one on the server. That one also goes when its job
/// is paused.
pub(super) fn next_step(
    work: &Connection,
    account: &AccountId,
    now: DateTime<Utc>,
) -> rusqlite::Result<Option<i64>> {
    let mut line = work.prepare_cached(&format!(
        "SELECT id FROM steps WHERE account = ?1 AND state = 'waiting' AND not_before <= ?2
             AND {GOES}
         ORDER BY is_urgent DESC, id",
    ))?;
    let mut older = work.prepare_cached(
        "SELECT s.id, s.state = 'waiting' AND s.not_before <= ?2
         FROM step_items mine
         CROSS JOIN step_items other ON other.message = mine.message AND other.step < mine.step
         CROSS JOIN steps s ON s.id = other.step
         WHERE mine.step = ?1 AND mine.outcome = 'waiting' AND other.outcome = 'waiting'
             AND s.state IN ('waiting', 'sent')
         ORDER BY s.id LIMIT 1",
    )?;
    let mut candidates = line.query(params![account.as_str(), Time(now)])?;
    while let Some(row) = candidates.next()? {
        let mut step: i64 = row.get(0)?;
        loop {
            let found: Option<(i64, bool)> = older
                .query_row(params![step, Time(now)], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?;
            match found {
                None => return Ok(Some(step)),
                Some((first, true)) => step = first,
                Some((_, false)) => break,
            }
        }
    }
    Ok(None)
}

/// `JobLog::next_at`.
pub(super) fn next_at(
    work: &Connection,
    account: &AccountId,
    now: DateTime<Utc>,
) -> rusqlite::Result<Option<DateTime<Utc>>> {
    if next_step(work, account, now)?.is_some() {
        return Ok(Some(now));
    }
    let (later, is_held_up): (Option<Time>, bool) = work
        .prepare_cached(&format!(
            // One of a paused job may be what another step waits for.
            "SELECT MIN(CASE WHEN not_before > ?2 THEN not_before END),
                 COALESCE(MIN(CASE WHEN {GOES} THEN not_before END) <= ?2, 0) AND EXISTS (
                     SELECT 1 FROM steps s WHERE s.state = 'sent' AND s.account = ?1)
             FROM steps WHERE account = ?1 AND state = 'waiting'",
        ))?
        .query_row(params![account.as_str(), Time(now)], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    let later = later.map(|Time(later)| later);
    let soon = is_held_up.then(|| now + Step::MEANWHILE);
    Ok(later.into_iter().chain(soon).min())
}
