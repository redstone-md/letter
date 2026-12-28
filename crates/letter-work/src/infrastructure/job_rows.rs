//! Jobs and their steps as they are read from `work.db`.

use letter_core::AccountId;
use letter_mail::{Job, JobId, JobTally, NewStep, Step, StepId, StepItem};
use rusqlite::{Connection, Params, Row};

use super::columns::{Columns, Json};

pub(super) const JOB: &str =
    "SELECT j.id, j.at, j.origin, j.change, j.reason, j.undo_of, j.state, j.total,
        j.done, j.refused, j.elsewhere, j.ambiguous,
        (SELECT u.id FROM jobs u WHERE u.undo_of = j.id AND u.state <> 'cancelled') AS undone_by
    FROM jobs j";
pub(super) const STEP: &str =
    "SELECT id, job, account, folder, uid_validity, action, state, attempts,
        uid_validity_after, error FROM steps";

pub(super) fn jobs(
    work: &Connection,
    sql: &str,
    values: impl Params,
) -> rusqlite::Result<Vec<Job>> {
    let mut statement = work.prepare_cached(sql)?;
    let jobs = statement.query_map(values, job)?;
    jobs.collect()
}

fn job(row: &Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        id: JobId(row.get("id")?),
        at: row.time("at")?,
        origin: row.word("origin")?,
        change: row.get::<_, Json<_>>("change")?.0,
        reason: row.get("reason")?,
        undo_of: row.get::<_, Option<i64>>("undo_of")?.map(JobId),
        undone_by: row.get::<_, Option<i64>>("undone_by")?.map(JobId),
        state: row.word("state")?,
        tally: JobTally {
            total: row.count("total")?,
            done: row.count("done")?,
            refused: row.count("refused")?,
            elsewhere: row.count("elsewhere")?,
            ambiguous: row.count("ambiguous")?,
        },
    })
}

pub(super) fn steps(
    work: &Connection,
    sql: &str,
    values: impl Params,
) -> rusqlite::Result<Vec<Step>> {
    let mut statement = work.prepare_cached(sql)?;
    let mut steps: Vec<Step> = statement
        .query_map(values, step)?
        .collect::<Result<_, _>>()?;
    let mut items = work.prepare_cached(
        "SELECT message, uid, was_seen, was_flagged, labels_before, uid_after, outcome
         FROM step_items WHERE step = ?1 ORDER BY position",
    )?;
    for step in &mut steps {
        step.content.items = items
            .query_map([step.id.0], item)?
            .collect::<Result<_, _>>()?;
    }
    Ok(steps)
}

fn step(row: &Row<'_>) -> rusqlite::Result<Step> {
    let account: String = row.get("account")?;
    Ok(Step {
        id: StepId(row.get("id")?),
        job: JobId(row.get("job")?),
        content: NewStep {
            account: AccountId::from_address(&account),
            folder: row.get("folder")?,
            uid_validity: row.get("uid_validity")?,
            action: row.get::<_, Json<_>>("action")?.0,
            items: Vec::new(),
        },
        state: row.word("state")?,
        attempts: row.count("attempts")?,
        uid_validity_after: row.get("uid_validity_after")?,
        error: row.get("error")?,
    })
}

fn item(row: &Row<'_>) -> rusqlite::Result<StepItem> {
    Ok(StepItem {
        key: row.key("message")?,
        uid: row.get("uid")?,
        was_seen: row.get("was_seen")?,
        was_flagged: row.get("was_flagged")?,
        labels_before: row.get::<_, Json<_>>("labels_before")?.0,
        uid_after: row.get("uid_after")?,
        outcome: row.word("outcome")?,
    })
}
