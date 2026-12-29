use std::collections::HashMap;

use chrono::DateTime;
use letter_accounts::AccountId;
use rusqlite::{Connection, Row};

use crate::{
    domain::{
        error::MailError,
        query::{Chip, Content, SearchQuery, SearchReach},
    },
    infrastructure::storage::ids::date_of,
};

/// Each count takes its rows from an index that holds nothing else.
const REACH: &str = "SELECT a.id, a.address,
    (SELECT MAX(f.compared_at) FROM folders f WHERE f.account = a.id AND f.role = 0),
    (SELECT SUM(MAX(f.remote_total - f.synced, 0)) FROM folders f WHERE f.account = a.id),
    (SELECT MIN((SELECT m.id FROM messages m WHERE m.folder = f.id ORDER BY m.id LIMIT 1))
        FROM folders f WHERE f.account = a.id),
    (SELECT SUM(f.without_text) FROM folders f WHERE f.account = a.id),
    (SELECT MAX((SELECT m.id FROM messages m
            WHERE m.folder = f.id AND m.stage = 0 AND m.uid IS NOT NULL
            ORDER BY m.id DESC LIMIT 1))
        FROM folders f WHERE f.account = a.id),
    (SELECT COUNT(*) FROM messages m WHERE m.account = a.id AND m.stage IN (1, 2)),
    (SELECT COUNT(*) FROM messages m JOIN folders f ON f.id = m.folder
        WHERE m.is_stand_in = 1 AND f.account = a.id),
    (SELECT COUNT(*) FROM folders f WHERE f.account = a.id AND f.compared_at IS NULL)
    FROM accounts a ORDER BY a.id";

/// What is here of the accounts that the query looks at.
pub(super) fn reach(
    connection: &Connection,
    query: &SearchQuery,
) -> Result<Vec<SearchReach>, MailError> {
    let wanted: Vec<&AccountId> = query
        .chips
        .iter()
        .filter_map(|chip| match chip {
            Chip::Account(account) => Some(account),
            _ => None,
        })
        .collect();
    let waiting = if asks_the_analysis(query) {
        not_analysed(connection)?
    } else {
        HashMap::new()
    };
    let mut statement = connection.prepare_cached(REACH)?;
    let mut accounts = statement
        .query_map([], reach_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    accounts.retain(|(_, reach)| wanted.is_empty() || wanted.contains(&&reach.account));
    Ok(accounts
        .into_iter()
        .map(|(number, reach)| SearchReach {
            not_analysed: waiting.get(&number).copied().unwrap_or_default(),
            ..reach
        })
        .collect())
}

fn reach_from_row(row: &Row<'_>) -> rusqlite::Result<(i64, SearchReach)> {
    let count = |index| -> rusqlite::Result<u64> {
        Ok(row
            .get::<_, Option<i64>>(index)?
            .unwrap_or_default()
            .cast_unsigned())
    };
    let date =
        |index| -> rusqlite::Result<_> { Ok(row.get::<_, Option<i64>>(index)?.and_then(date_of)) };
    let compared_at: Option<i64> = row.get(2)?;
    let reach = SearchReach {
        account: AccountId::from_address(&row.get::<_, String>(1)?),
        compared_at: compared_at.and_then(|seconds| DateTime::from_timestamp(seconds, 0)),
        missing: count(3)?,
        oldest: date(4)?,
        only_headers: count(5)?,
        texts_since: date(6)?,
        cut: count(7)?,
        unreadable: count(8)?,
        folders_not_compared: count(9)?,
        not_analysed: 0,
    };
    Ok((row.get(0)?, reach))
}

/// The place of such a message is Unclear, and it is found there.
fn asks_the_analysis(query: &SearchQuery) -> bool {
    query
        .chips
        .iter()
        .any(|chip| matches!(chip, Chip::Type(_) | Chip::Has(Content::Mark(_))))
}

/// Mail that waits, and mail whose analysis broke off before it had a type.
fn not_analysed(connection: &Connection) -> rusqlite::Result<HashMap<i64, u64>> {
    connection
        .prepare_cached(
            "SELECT account, COUNT(*) FROM (
                 SELECT account FROM messages INDEXED BY messages_waiting WHERE analysis = 0
                 UNION ALL
                 SELECT account FROM messages INDEXED BY messages_without_kind
                     WHERE analysis = 2 AND kind IS NULL)
             GROUP BY account",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get::<_, i64>(1)?.cast_unsigned()))
        })?
        .collect()
}
