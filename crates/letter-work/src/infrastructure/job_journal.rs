//! What the journal and the line of running jobs ask, without reading every
//! message of a large job.

use letter_attention::{Decision, DecisionId};
use letter_core::{AccountId, MessageKey, PortError};
use letter_mail::{ItemOutcome, Job, JobId};
use rusqlite::params;

use super::{
    columns::Columns,
    decisions::Decisions,
    job_rows::{JOB, jobs},
};
use crate::store::WorkStore;

/// As in the index `jobs_untold`.
const UNTOLD: &str = "j.is_told = 0 AND j.state = 'done' AND \
     (j.refused + j.ambiguous > 0 OR j.undo_of IS NOT NULL AND j.elsewhere > 0)";

/// A message that a server did not change as wished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobTrouble {
    pub message: MessageKey,
    pub outcome: ItemOutcome,
    /// The words of the server about its step.
    pub error: Option<String>,
}

impl WorkStore {
    /// Jobs that ended and that a server did not carry out for every message,
    /// as long as nobody was told of it. The oldest first. An undo is among
    /// them also when mail had left its place meanwhile.
    pub fn untold_refusals(&self) -> Result<Vec<Job>, PortError> {
        self.read(|work| {
            let untold = format!("{JOB} WHERE {UNTOLD} ORDER BY j.id");
            Ok(jobs(work, &untold, [])?)
        })
    }

    /// The user knows what became of these jobs.
    pub fn told_of(&self, told: &[JobId]) -> Result<(), PortError> {
        self.write(|work| {
            let mut tell = work.prepare_cached("UPDATE jobs SET is_told = 1 WHERE id = ?1")?;
            for job in told {
                tell.execute([job.0])?;
            }
            Ok(())
        })
    }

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
