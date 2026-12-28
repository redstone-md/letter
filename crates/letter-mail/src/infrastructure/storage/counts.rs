use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::Place;
use rusqlite::{Connection, Params};

use super::{MailStore, ids::first_at};
use crate::domain::{error::MailError, placement::PlaceCount};

/// Received messages that no copy stands for, by their oldest copy. There are
/// none as long as the triggers do their work.
const WITHOUT_PLACE: &str = "SELECT MIN(id) FROM messages
    WHERE outgoing = 0 AND role NOT IN (2, 5) GROUP BY account, stamp HAVING MAX(shown) = 0";

impl MailStore {
    /// Received messages by place, in the order of `Place::ALL`. Empty places
    /// are listed with zero, so the sum can be compared.
    pub fn place_counts(&self, account: Option<&AccountId>) -> Result<Vec<PlaceCount>, MailError> {
        counted(
            &self.reader(),
            "SELECT c.place, SUM(c.total), SUM(c.unread)
             FROM place_counts c JOIN accounts a ON a.id = c.account
             WHERE ?1 IS NULL OR a.address = ?1 GROUP BY c.place",
            [account.map(AccountId::as_str)],
        )
    }

    /// `place_counts` of what arrived since a moment, counted one by one.
    pub fn place_counts_since(&self, since: DateTime<Utc>) -> Result<Vec<PlaceCount>, MailError> {
        counted(
            &self.reader(),
            "SELECT place, COUNT(*), SUM(seen = 0) FROM messages
             WHERE id >= ?1 AND shown = 1 GROUP BY place",
            [first_at(since)],
        )
    }

    /// How many messages were received, counted without looking at places. The
    /// sum of `place_counts` must be the same. It reads every message.
    pub fn received(&self) -> Result<u64, MailError> {
        let received: i64 = self.reader().query_row(
            "SELECT COALESCE(SUM(messages), 0) FROM (
                 SELECT COUNT(DISTINCT stamp) AS messages FROM messages
                 WHERE outgoing = 0 AND role NOT IN (2, 5) GROUP BY account)",
            [],
            |row| row.get(0),
        )?;
        Ok(received.cast_unsigned())
    }

    /// Counts every message anew and lets those that stand nowhere stand in
    /// their place again. Returns how many there were.
    pub fn mend_places(&self) -> Result<usize, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let mended = transaction.execute(
            &format!("UPDATE messages SET shown = 1 WHERE id IN ({WITHOUT_PLACE})"),
            [],
        )?;
        transaction.execute("DELETE FROM place_counts", [])?;
        transaction.execute(
            "INSERT INTO place_counts (account, place, total, unread)
             SELECT account, place, COUNT(*), SUM(seen = 0) FROM messages
             WHERE shown = 1 GROUP BY account, place",
            [],
        )?;
        transaction.commit()?;
        Ok(mended)
    }
}

fn counted(
    connection: &Connection,
    sql: &str,
    values: impl Params,
) -> Result<Vec<PlaceCount>, MailError> {
    let mut counts = Place::ALL.map(|place| PlaceCount {
        place,
        ..PlaceCount::default()
    });
    let mut statement = connection.prepare_cached(sql)?;
    let mut rows = statement.query(values)?;
    while let Some(row) = rows.next()? {
        let place = Place::from_code(row.get(0)?);
        if let Some(count) = counts.iter_mut().find(|count| count.place == place) {
            count.total += row.get::<_, i64>(1)?.cast_unsigned();
            count.unread += row.get::<_, i64>(2)?.cast_unsigned();
        }
    }
    Ok(counts.to_vec())
}
