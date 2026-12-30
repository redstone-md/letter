use std::collections::HashSet;

use rusqlite::params;

use super::{Columns, Plan};
use crate::{
    domain::{
        error::MailError,
        message::{MessageId, MessageSummary},
        query::{Chip, SearchQuery},
    },
    infrastructure::storage::{MailStore, queries::rows_by_id},
};

impl MailStore {
    /// Those of these messages that meet every limit of the query, newest
    /// first and each once. Its words and numbers are not looked at: whoever
    /// named the messages read more of them than is here.
    pub(crate) fn fitting(
        &self,
        query: &SearchQuery,
        ids: &[MessageId],
    ) -> Result<Vec<MessageSummary>, MailError> {
        let limits = SearchQuery {
            words: Vec::new(),
            chips: query
                .chips
                .iter()
                .filter(|chip| !matches!(chip, Chip::Case(_)))
                .cloned()
                .collect(),
            started: query.started,
        };
        let connection = self.searcher();
        let connection = connection.unchecked_transaction()?;
        let plan = Plan::new(&connection, &limits)?;
        let limits = plan.limits();
        let ids: Vec<i64> = ids.iter().map(|id| id.0).collect();
        let ids = serde_json::Value::from(ids).to_string();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT m.id FROM messages m
             WHERE m.id IN (SELECT value FROM json_each(?1)) AND m.id >= ?2 AND m.id < ?3
               AND (?4 IS NULL OR m.id IN (
                   SELECT rowid FROM search_headers WHERE search_headers MATCH ?4)){limits}"
        ))?;
        let (first, below) = plan.range;
        let marks = plan.in_headers(Columns::All);
        let fitting: Vec<i64> = statement
            .query_map(params![ids, first, below, marks], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut rows = rows_by_id(&connection, &fitting)?;
        let mut met = HashSet::new();
        rows.retain(|row| met.insert(row.key.clone()));
        Ok(rows)
    }
}
