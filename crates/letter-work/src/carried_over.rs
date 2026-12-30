//! What stays true whatever copy the user goes back to.

use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::Connection;

use crate::error::WorkError;

/// A kept mail whose item was settled in the copy stays at least so long: the
/// user may have gone back to find just this one.
const SETTLED_STAYS: TimeDelta = TimeDelta::days(30);

/// When the copies into the user's folder were made, and that a digest was
/// told. Old dates would raise a false alarm or tell the same twice.
const NOTES: &str = "
    DELETE FROM main.signals WHERE name LIKE 'copy-folder/%';
    INSERT INTO main.signals(name, at)
        SELECT name, at FROM here.signals WHERE name LIKE 'copy-folder/%' OR name = 'digest'
        ON CONFLICT(name) DO UPDATE SET at = excluded.at;";

/// Mail that came after the copy may be gone from its server already, and then
/// its source exists nowhere else.
const KEPT_MAIL: &str = "
    INSERT INTO main.kept(message, size, is_complete, server_deletes_at, release_at, source)
        SELECT message, size, is_complete, server_deletes_at, release_at, source
        FROM here.kept WHERE true
        ON CONFLICT(message) DO UPDATE SET size = excluded.size,
            is_complete = excluded.is_complete, source = excluded.source
        WHERE (excluded.is_complete, excluded.size) > (kept.is_complete, kept.size);";

/// The lists have the wish already, so they stay left.
const NEWSLETTERS: &str = "
    DELETE FROM main.unsubscribed WHERE EXISTS (
        SELECT 1 FROM here.unsubscribed h WHERE h.state = 'ended'
            AND h.account = unsubscribed.account AND h.newsletter = unsubscribed.newsletter);
    INSERT INTO main.unsubscribed(account, newsletter, sender, message, marks, state,
            send_after, added_at, ended_at, attempts, result, wrote_again_at)
        SELECT account, newsletter, sender, message, marks, state,
            send_after, added_at, ended_at, attempts, result, wrote_again_at
        FROM here.unsubscribed WHERE state = 'ended';";

/// What has rung once does not ring again, not as a repetition either.
const TOLD_ALERTS: &str = "
    UPDATE main.alerts SET state = 'posted', posted_at = told.posted_at,
        repeated_at = COALESCE(told.repeated_at, told.posted_at)
    FROM here.alerts told
    WHERE told.mark = alerts.mark AND told.posted_at IS NOT NULL AND alerts.state = 'due';";

/// Brings into `stage`, a copy that is about to take the place of the file
/// `here`, what going back must not take away.
pub(crate) fn carry_over(
    here: &Path,
    stage: &mut Connection,
    now: DateTime<Utc>,
) -> Result<(), WorkError> {
    let name = here
        .to_str()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not UTF-8"))?;
    stage.execute("ATTACH DATABASE ?1 AS here", [name])?;
    let transaction = stage.transaction()?;
    for part in [NOTES, KEPT_MAIL, NEWSLETTERS, TOLD_ALERTS] {
        transaction.execute_batch(part)?;
    }
    transaction.execute(
        "UPDATE main.kept SET release_at = ?1 WHERE release_at < ?1",
        [(now + SETTLED_STAYS).timestamp_millis()],
    )?;
    transaction.commit()?;
    stage.execute_batch("DETACH DATABASE here")?;
    Ok(())
}
