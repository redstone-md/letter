//! What is known about a party or an address before a moment.

use chrono::{DateTime, Utc};
use letter_attention::SenderHistory;
use rusqlite::{Connection, OptionalExtension, ToSql, named_params, params, types::FromSqlError};

use super::columns::{Columns, Json, Time};
use crate::error::WorkError;

/// Which of the two names of a sender is asked about.
#[derive(Debug, Clone, Copy)]
pub(super) enum Role {
    Party,
    Address,
}

impl Role {
    /// The column of `observations`.
    fn column(self) -> &'static str {
        match self {
            Self::Party => "party",
            Self::Address => "address",
        }
    }

    /// The number in `mail_counts`.
    fn number(self) -> i64 {
        match self {
            Self::Party => 0,
            Self::Address => 1,
        }
    }
}

/// `recipients` are the names under which the user may have written to the
/// sender.
pub(super) fn history(
    work: &Connection,
    role: Role,
    id: Option<i64>,
    recipients: &Json<Vec<String>>,
    before: DateTime<Utc>,
) -> Result<SenderHistory, WorkError> {
    let mut history = SenderHistory {
        written_to: work
            .prepare_cached(
                "SELECT COUNT(DISTINCT observation) AS count FROM written
                 WHERE recipient IN (SELECT id FROM names
                     WHERE name IN (SELECT value FROM json_each(?1))) AND at < ?2",
            )?
            .query_row(params![recipients, Time(before)], |row| row.count("count"))?,
        ..SenderHistory::default()
    };
    let Some(id) = id else {
        return Ok(history);
    };
    let ends = Ends {
        work,
        column: role.column(),
        id,
        before,
    };
    for is_proven in [false, true] {
        let Some((first, last)) = ends.of("is_proven", &is_proven)? else {
            continue;
        };
        if is_proven {
            history.first_proven = Some(first);
            history.last_proven = Some(last);
        }
        history.first_seen = Some(history.first_seen.map_or(first, |other| other.min(first)));
        history.last_seen = Some(history.last_seen.map_or(last, |other| other.max(last)));
    }
    let mut statement = work.prepare_cached(&format!(
        "SELECT hop, SUM(count) AS count, SUM(count * is_proven) AS proven FROM (
             SELECT hop, count, is_proven FROM mail_counts
             WHERE role = :role AND name = :id AND span < :before >> 28
             UNION ALL
             SELECT COALESCE(hop, ''), 1, is_proven FROM observations
             WHERE {} = :id AND is_proven IN (0, 1)
                 AND at >= (:before >> 28) << 28 AND at < :before)
         GROUP BY hop HAVING SUM(count) > 0 ORDER BY SUM(count) DESC, hop",
        role.column()
    ))?;
    let asked = named_params! {":role": role.number(), ":id": id, ":before": Time(before)};
    let mut rows = statement.query(asked)?;
    while let Some(row) = rows.next()? {
        let count = row.count("count")?;
        history.count = history.count.saturating_add(count);
        history.proven = history.proven.saturating_add(row.count("proven")?);
        let hop: String = row.get("hop")?;
        if hop.is_empty() {
            continue;
        }
        if let Some((first, last)) = ends.of("hop", &hop)? {
            let network = hop
                .parse()
                .map_err(|error| rusqlite::Error::from(FromSqlError::other(error)))?;
            history.networks.push((network, count, first, last));
        }
    }
    Ok(history)
}

type FirstAndLast = (DateTime<Utc>, DateTime<Utc>);

/// Finds the first and the last mail of a sender, each with one step in an
/// index.
struct Ends<'a> {
    work: &'a Connection,
    column: &'static str,
    id: i64,
    before: DateTime<Utc>,
}

impl Ends<'_> {
    /// Of the mail whose column `kind` has this value.
    fn of(&self, kind: &str, value: &dyn ToSql) -> Result<Option<FirstAndLast>, WorkError> {
        let end = |order: &str| {
            self.work
                .prepare_cached(&format!(
                    "SELECT at FROM observations WHERE {} = ?1 AND {kind} = ?2 AND at < ?3
                     ORDER BY at {order} LIMIT 1",
                    self.column
                ))?
                .query_row(params![self.id, value, Time(self.before)], |row| {
                    row.time("at")
                })
                .optional()
        };
        Ok(end("ASC")?.zip(end("DESC")?))
    }
}
