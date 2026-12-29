//! What the journal and the line of running jobs ask, without reading every
//! message of a large job.

use letter_attention::{Decision, DecisionId};
use letter_core::{AccountId, MessageKey, PortError};
use letter_mail::{ItemOutcome, JobId};
use rusqlite::params;

use super::{columns::Columns, decisions::Decisions};
use crate::store::WorkStore;

/// A message that a server did not change as wished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobTrouble {
    pub message: MessageKey,
    pub outcome: ItemOutcome,
    /// The words of the server about its step.
    pub error: Option<String>,
}

impl WorkStore {
    /// One line of the journal of decisions.
    pub fn decision_by_id(&self, id: DecisionId) -> Result<Option<Decision>, PortError> {
        self.read(|work| Decisions(work).by_id(id))
    }

    /// The mailboxes of a job and how many of its messages each has. Empty when
    /// its steps were dropped with age.
    pub fn job_accounts(&self, job: JobId) -> Result<Vec<(AccountId, u64)>, PortError> {
        self.read(|work| {
            let mut find = work.prepare_cached(
                "SELECT s.account, SUM((SELECT COUNT(*) FROM step_items i WHERE i.step = s.id))
                     AS messages
                 FROM steps s WHERE s.job = ?1 GROUP BY s.account ORDER BY messages DESC, s.account",
            )?;
            let found = find.query_map([job.0], |row| {
                let account: String = row.get(0)?;
                Ok((
                    AccountId::from_address(&account),
                    row.count("messages")?.into(),
                ))
            })?;
            Ok(found.collect::<Result<_, _>>()?)
        })
    }

    /// The mailboxes where a job still has something to do.
    pub fn accounts_left(&self, job: JobId) -> Result<Vec<AccountId>, PortError> {
        self.read(|work| {
            let mut find = work.prepare_cached(
                "SELECT DISTINCT account FROM steps
                 WHERE job = ?1 AND state IN ('prepared', 'waiting', 'sent') ORDER BY account",
            )?;
            let found = find.query_map([job.0], |row| {
                Ok(AccountId::from_address(&row.get::<_, String>(0)?))
            })?;
            Ok(found.collect::<Result<_, _>>()?)
        })
    }

    /// The messages of a job that were refused, changed elsewhere, gone or not
    /// to be told apart, in the order of the job.
    pub fn job_troubles(&self, job: JobId, limit: usize) -> Result<Vec<JobTrouble>, PortError> {
        self.read(|work| {
            let mut find = work.prepare_cached(
                "SELECT i.message, i.outcome, s.error
                 FROM steps s CROSS JOIN step_items i ON i.step = s.id
                 WHERE s.job = ?1 AND i.outcome NOT IN ('waiting', 'done', 'unchanged')
                 ORDER BY s.id, i.position LIMIT ?2",
            )?;
            let found = find.query_map(params![job.0, limit as i64], |row| {
                Ok(JobTrouble {
                    message: row.key("message")?,
                    outcome: row.word("outcome")?,
                    error: row.get("error")?,
                })
            })?;
            Ok(found.collect::<Result<_, _>>()?)
        })
    }
}
