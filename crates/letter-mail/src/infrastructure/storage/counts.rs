use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::Place;
use rusqlite::{Connection, Params, params};

use super::{
    MailStore,
    ids::{date_of, first_at},
};
use crate::domain::{
    error::MailError,
    message::MessageId,
    placement::{Arrival, PlaceCount},
};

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

    /// The received messages that `place_counts` counts, one by one, from a
    /// moment on. The oldest comes first.
    pub fn arrivals_since(&self, since: DateTime<Utc>) -> Result<Vec<Arrival>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT id, place FROM messages WHERE id >= ?1 AND shown = 1 ORDER BY id",
        )?;
        let arrivals = statement.query_map([first_at(since)], |row| {
            let id = row.get(0)?;
            Ok(Arrival {
                id: MessageId(id),
                place: Place::from_code(row.get(1)?),
                at: date_of(id).unwrap_or(since),
            })
        })?;
        Ok(arrivals.collect::<Result<_, _>>()?)
    }

    /// How many messages `MailScope::Unread` finds in each account; accounts
    /// without any are left out. Only what came later is counted one by one.
    pub fn unread_before(
        &self,
        moment: DateTime<Utc>,
    ) -> Result<HashMap<AccountId, u64>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            // Without the hint SQLite reads every message of every account.
            "SELECT a.address, SUM(c.unread) - COALESCE(MAX(later.unread), 0) AS older
             FROM accounts a JOIN place_counts c ON c.account = a.id
             LEFT JOIN (
                 SELECT account, COUNT(*) AS unread FROM messages NOT INDEXED
                 WHERE id >= ?1 AND shown = 1 AND seen = 0 AND place <> ?2
                 GROUP BY account) later ON later.account = a.id
             WHERE c.place <> ?2 GROUP BY a.id HAVING older > 0",
        )?;
        let values = params![first_at(moment), Place::Spam.code()];
        let rows = statement.query_map(values, |row| {
            let address: String = row.get(0)?;
            Ok((
                AccountId::from_address(&address),
                row.get::<_, i64>(1)?.cast_unsigned(),
            ))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// How many messages were received, counted without looking at places. The
    /// sum of `place_counts` must be the same. It reads every message,
    /// away from the connections that the interface waits for.
    pub fn received(&self) -> Result<u64, MailError> {
        let received: i64 = self.searcher().query_row(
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
