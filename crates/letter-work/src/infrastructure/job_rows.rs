//! Jobs and their steps as they stand in `work.db`.

use std::collections::HashMap;

use letter_core::{AccountId, MessageKey};
use letter_mail::{Build, Job, JobId, JobTally, NewJob, NewStep, Step, StepId, StepItem};
use rusqlite::{Connection, Params, Row, params};

use super::columns::{Columns, Json, Time, Word};

pub(super) const JOB: &str =
    "SELECT j.id, j.at, j.origin, j.change, j.reason, j.undo_of, j.state, j.is_paused, j.total,
        j.done, j.refused, j.elsewhere, j.ambiguous,
        (SELECT u.id FROM jobs u WHERE u.undo_of = j.id AND u.state <> 'cancelled') AS undone_by
    FROM jobs j";
pub(super) const STEP: &str =
    "SELECT id, job, account, folder, uid_validity, action, state, attempts,
        went_out, target_next, uid_validity_after, error FROM steps";

const ITEM: &str = "SELECT message, uid, was_seen, was_flagged, labels_before, uid_after, outcome,
        size, arrived_at";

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
        is_paused: row.get("is_paused")?,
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
    let mut items = work.prepare_cached(&format!(
        "{ITEM} FROM step_items WHERE step = ?1 ORDER BY position"
    ))?;
    for step in &mut steps {
        step.content.items = items
            .query_map([step.id.0], item)?
            .collect::<Result<_, _>>()?;
    }
    Ok(steps)
}

/// `JobLog::steps_about`, without reading the other items of a large job.
pub(super) fn steps_about(
    work: &Connection,
    job: JobId,
    messages: &[MessageKey],
) -> rusqlite::Result<Vec<Step>> {
    let mut find = work.prepare_cached(&format!(
        "{ITEM}, i.step FROM step_items i CROSS JOIN steps s ON s.id = i.step
         WHERE i.message = ?1 AND s.job = ?2"
    ))?;
    let mut items = HashMap::<i64, Vec<StepItem>>::new();
    for message in messages {
        let mut rows = find.query(params![message.to_string(), job.0])?;
        while let Some(row) = rows.next()? {
            let found = item(row)?;
            items.entry(row.get("step")?).or_default().push(found);
        }
    }
    let mut head = work.prepare_cached(&format!("{STEP} WHERE id = ?1"))?;
    let mut found = Vec::with_capacity(items.len());
    for (id, items) in items {
        let mut about = head.query_row([id], step)?;
        about.content.items = items;
        found.push(about);
    }
    found.sort_unstable_by_key(|step| step.id);
    Ok(found)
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
        went_out: row.get("went_out")?,
        target_next: row.get("target_next")?,
        uid_validity_after: row.get("uid_validity_after")?,
        error: row.get("error")?,
    })
}

fn item(row: &Row<'_>) -> rusqlite::Result<StepItem> {
    let arrived: Option<Time> = row.get("arrived_at")?;
    let size: Option<u32> = row.get("size")?;
    Ok(StepItem {
        key: row.key("message")?,
        uid: row.get("uid")?,
        was_seen: row.get("was_seen")?,
        was_flagged: row.get("was_flagged")?,
        labels_before: row.get::<_, Json<_>>("labels_before")?.0,
        uid_after: row.get("uid_after")?,
        outcome: row.word("outcome")?,
        build: size.map(|size| Build {
            size,
            internal_date: arrived.map(|Time(at)| at),
        }),
    })
}

pub(super) fn add_step(
    work: &Connection,
    id: i64,
    job: &NewJob,
    step: &NewStep,
) -> rusqlite::Result<()> {
    let is_open = step.items.iter().any(StepItem::is_waiting);
    let number: i64 = work
        .prepare_cached(
            "INSERT INTO steps(job, account, folder, uid_validity, action, state, is_urgent,
                 not_before)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) RETURNING id",
        )?
        .query_row(
            params![
                id,
                step.account.as_str(),
                step.folder,
                step.uid_validity,
                Json(&step.action),
                if is_open { "prepared" } else { "done" },
                job.is_urgent,
                job.hold_until.map_or(0, |until| until.timestamp_millis()),
            ],
            |row| row.get(0),
        )?;
    let mut insert = work.prepare_cached(
        "INSERT INTO step_items(step, position, message, uid, was_seen, was_flagged,
             labels_before, uid_after, outcome, size, arrived_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    for (position, item) in step.items.iter().enumerate() {
        insert.execute(params![
            number,
            position as i64,
            item.key.to_string(),
            item.uid,
            item.was_seen,
            item.was_flagged,
            Json(&item.labels_before),
            item.uid_after,
            Word(item.outcome),
            item.build.map(|build| build.size),
            item.build.and_then(|build| build.internal_date).map(Time),
        ])?;
    }
    Ok(())
}
