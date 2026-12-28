//! Ids that follow the date: a page of a list is a range of ids, and every
//! index that ends with the id is sorted by date without a column for it.

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::Connection;

use crate::domain::message::IncomingMessage;

/// So many messages come in before the sequence starts again.
const SEQUENCE_BITS: u32 = 20;
/// Far beyond every date in use, and small enough to be shifted.
const LAST_SECOND: i64 = 1 << 41;

/// Where a message stands in lists. The arrival decides, because senders put
/// any date into `Date`: one from the past would sink their mail out of sight,
/// one from the future would hold it on top. Mail of the user's own has a true
/// `Date`, while an import may have stamped it with the day of the import.
pub(super) fn position(message: &IncomingMessage, outgoing: bool) -> DateTime<Utc> {
    let date = match message.arrival.at {
        Some(arrival) if !outgoing => arrival,
        _ => message.sent_at,
    };
    date.min(Utc::now() + TimeDelta::days(1))
}

/// The first id that a message of this moment can have.
pub(super) fn first_at(date: DateTime<Utc>) -> i64 {
    first_of(date.timestamp())
}

fn first_of(second: i64) -> i64 {
    second.clamp(-LAST_SECOND, LAST_SECOND) << SEQUENCE_BITS
}

pub(super) fn date_of(id: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(id >> SEQUENCE_BITS, 0)
}

/// A new id of a moment. The sequence never goes back, so an id that a window
/// still holds after its message was deleted does not name another one.
pub(super) fn next_at(connection: &Connection, date: DateTime<Utc>) -> rusqlite::Result<i64> {
    let sequence: i64 = connection
        .prepare_cached("UPDATE sequence SET last = last + 1 RETURNING last")?
        .query_row([], |row| row.get(0))?;
    let mut is_taken = connection.prepare_cached("SELECT 1 FROM messages WHERE id = ?1")?;
    let mut id = first_at(date) + sequence % (1 << SEQUENCE_BITS);
    while is_taken.exists([id])? {
        id += 1;
    }
    Ok(id)
}
