//! Ids that follow the date: a page of a list is a range of ids, and every
//! index that ends with the id is sorted by date without a column for it.

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::message::IncomingMessage;

/// Room for a million messages of the same second.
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

/// The next free id of a moment.
pub(super) fn next_at(connection: &Connection, date: DateTime<Utc>) -> rusqlite::Result<i64> {
    let mut statement = connection.prepare_cached(
        "SELECT id FROM messages WHERE id >= ?1 AND id < ?2 ORDER BY id DESC LIMIT 1",
    )?;
    let mut first = first_at(date);
    loop {
        let end = first + (1 << SEQUENCE_BITS);
        let last: Option<i64> = statement
            .query_row(params![first, end], |row| row.get(0))
            .optional()?;
        match last {
            None => return Ok(first),
            Some(last) if last + 1 < end => return Ok(last + 1),
            // The second is full; the next one takes the message.
            Some(_) => first = end,
        }
    }
}
