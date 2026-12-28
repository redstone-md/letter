//! Finding messages by words and by everything that is known about them.

mod expression;
mod fallback;
mod files;
mod index;
mod letters;
mod plan;
mod reach;
mod spelling;
mod walk;

use letter_accounts::AccountId;
use rusqlite::{Connection, params};

pub(super) use self::index::index_message;
use self::{
    expression::Columns,
    files::WantedFiles,
    plan::Plan,
    walk::{Found, walk},
};
use super::{MailStore, queries::summaries};
use crate::domain::{
    error::MailError,
    message::MessageSummary,
    query::{Chip, FoundFile, SearchQuery, SearchResults},
};

/// A longer query is a pasted text; its first words find the message, too.
const MAX_WORDS: usize = 24;
/// Bytes. No word or phrase that somebody looks for is longer.
const LONGEST_WORD: usize = 1000;
/// Counting further would take longer than the next key, and nobody reads the
/// difference. Longer pages are counted to their end.
const COUNTED: usize = 5_000;
/// Files stand above the messages, so there are fewer of them.
const MAX_FILES: usize = 50;

impl MailStore {
    /// Finds messages that contain every word of the query, newest first. A
    /// word also finds longer ones that begin with it; up to three letters do
    /// so only when subject, people and file names contain every word.
    pub fn search(
        &self,
        account: Option<&AccountId>,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let mut words = query.split_whitespace().map(str::to_owned).collect();
        split_off_words(&mut words);
        let query = SearchQuery {
            words,
            chips: account.cloned().map(Chip::Account).into_iter().collect(),
            started: None,
        };
        let connection = self.searcher();
        let connection = connection.unchecked_transaction()?;
        let plan = Plan::new(&connection, &query)?;
        if plan.words.is_empty() {
            return Ok(Vec::new());
        }
        let found = walk(&connection, &plan, Columns::All, limit)?;
        page(&connection, &found.ids)
    }

    /// Answers a query with its newest messages, the files that it names, and
    /// what it could not look at.
    ///
    /// Words are found as in `search`. When nothing has all of them, similar
    /// words are tried in their place and named in `corrected`.
    pub fn find(&self, query: &SearchQuery, limit: usize) -> Result<SearchResults, MailError> {
        let connection = self.searcher();
        // All parts of the answer come from one state of the mail, whatever a
        // synchronisation writes meanwhile.
        let connection = connection.unchecked_transaction()?;
        let mut query = query.clone();
        let left_out = split_off_words(&mut query.words);
        let mut results = SearchResults {
            left_out,
            reach: reach::reach(&connection, &query)?,
            ..SearchResults::default()
        };
        if query.words.is_empty() && query.chips.is_empty() {
            return Ok(results);
        }
        let search = Search {
            connection: &connection,
            query: &query,
            counted: COUNTED.max(limit),
        };
        let mut plan = Plan::new(&connection, &query)?;
        // Signs alone are no word, and must not find everything.
        if plan.words.is_empty() && query.chips.is_empty() {
            return Ok(results);
        }
        let mut found = search.all(&plan)?;
        if found.ids.is_empty() {
            results.other_layout = search.other_layout()?;
            if results.other_layout.is_none()
                && let Some(repaired) = search.repaired(&plan)?
            {
                (plan, found, results.corrected) = repaired;
            }
        }
        if found.ids.is_empty() {
            results.obstacle = search.obstacle()?;
        }
        results.total = found.ids.len() as u64;
        results.has_more = found.has_more;
        results.accounts = search.accounts(&found)?;
        results.files = search.files(&plan, &found, limit.min(MAX_FILES))?;
        found.ids.truncate(limit);
        results.messages = page(&connection, &found.ids)?;
        Ok(results)
    }
}

/// Leaves as many words as a search can take and returns the others.
fn split_off_words(words: &mut Vec<String>) -> Vec<String> {
    let (mut searched, mut left_out) = (Vec::new(), Vec::new());
    for word in words.drain(..) {
        let is_taken = searched.len() < MAX_WORDS && word.len() <= LONGEST_WORD;
        let side = if is_taken {
            &mut searched
        } else {
            &mut left_out
        };
        side.push(word);
    }
    *words = searched;
    left_out
}

fn page(connection: &Connection, ids: &[i64]) -> Result<Vec<MessageSummary>, MailError> {
    let ids = serde_json::Value::from(ids).to_string();
    summaries(connection, "SELECT value FROM json_each(?1)", params![ids])
}

/// One query on its way to an answer.
struct Search<'a> {
    connection: &'a Connection,
    query: &'a SearchQuery,
    /// So many messages are counted.
    counted: usize,
}

impl Search<'_> {
    fn all(&self, plan: &Plan) -> rusqlite::Result<Found> {
        self.up_to(self.counted, plan)
    }

    fn up_to(&self, limit: usize, plan: &Plan) -> rusqlite::Result<Found> {
        walk(self.connection, plan, Columns::All, limit)
    }

    fn accounts(&self, found: &Found) -> rusqlite::Result<Vec<AccountId>> {
        let accounts = self
            .connection
            .prepare_cached("SELECT id, address FROM accounts ORDER BY id")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<(i64, String)>, _>>()?;
        Ok(accounts
            .into_iter()
            .filter(|(number, _)| found.accounts.contains(number))
            .map(|(_, address)| AccountId::from_address(&address))
            .collect())
    }

    fn files(&self, plan: &Plan, found: &Found, limit: usize) -> rusqlite::Result<Vec<FoundFile>> {
        let Some(wanted) = WantedFiles::new(self.query, plan) else {
            return Ok(Vec::new());
        };
        if found.ids.is_empty() || plan.words.is_empty() {
            return wanted.read(self.connection, &found.ids, limit);
        }
        let named = walk(self.connection, plan, Columns::Files, limit)?;
        wanted.read(self.connection, &named.ids, limit)
    }
}
