//! Newsletters that the user left. `foreign` saw to it that none of these wishes
//! goes on by itself.

use rusqlite::Connection;

use super::{AddedWork, rows::Rows};
use crate::error::WorkError;

/// The letter to the list under the number it has here. No letter ever has the
/// number 0.
const RESULT: &str = "CASE WHEN s.result ->> '$.written' IS NULL THEN s.result
    ELSE json_object('written', COALESCE((
        SELECT m.id FROM stage.outbox o JOIN main.outbox m ON m.rfc_id = o.rfc_id
        WHERE o.id = s.result ->> '$.written'), 0)) END";

/// What was done over there after the wish here need not be done again.
const IS_DONE: &str = "ON CONFLICT(account, newsletter) DO UPDATE SET state = excluded.state,
        ended_at = excluded.ended_at, result = excluded.result, attempts = excluded.attempts,
        wrote_again_at = excluded.wrote_again_at
    WHERE unsubscribed.state IN ('held', 'asking') AND excluded.state = 'ended'
        AND excluded.ended_at >= unsubscribed.added_at";

/// Comes after the letters, for their numbers.
pub(super) fn merge_newsletters(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    added.newsletters = Rows {
        table: "unsubscribed",
        changed: &[("result", RESULT)],
        from: "WHERE 1 ORDER BY s.id",
        conflict: IS_DONE,
    }
    .add(work, [])?;
    Ok(())
}
