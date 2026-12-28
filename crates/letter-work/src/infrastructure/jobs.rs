//! `JobLog`.

use chrono::{DateTime, Utc};
use letter_core::{AccountId, MessageKey, PortError};
use letter_mail::{
    Departure, ItemOutcome, Job, JobId, JobLog, JobTally, NewJob, Step, StepId, StepItem,
    StepResult,
};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    columns::{Json, Time, Word},
    job_line::{CANCELLABLE, next_at, next_step},
    job_rows::{JOB, STEP, add_step, jobs, steps, steps_about},
};
use crate::{error::WorkError, store::WorkStore};

impl JobLog for WorkStore {
    fn add(&self, at: DateTime<Utc>, job: &NewJob) -> Result<JobId, PortError> {
        self.write(|work| {
            let items = || job.steps.iter().flat_map(|step| &step.items);
            let is_open = items().any(StepItem::is_waiting);
            let id: i64 = work.query_row(
                "INSERT INTO jobs(at, origin, change, reason, undo_of, is_urgent, hold_until,
                     state, total)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) RETURNING id",
                params![
                    Time(at),
                    Word(job.origin),
                    Json(&job.change),
                    job.reason,
                    job.undo_of.map(|job| job.0),
                    job.is_urgent,
                    job.hold_until.map(Time),
                    if is_open { "waiting" } else { "done" },
                    items().count() as i64,
                ],
                |row| row.get(0),
            )?;
            for step in &job.steps {
                add_step(work, id, job, step)?;
            }
            count(work, id, items().map(|item| item.outcome))?;
            Ok(JobId(id))
        })
    }

    fn start(&self, job: JobId) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE steps SET state = 'waiting' WHERE job = ?1 AND state = 'prepared'",
                [job.0],
            )?;
            Ok(())
        })
    }

    fn take(&self, account: &AccountId, now: DateTime<Utc>) -> Result<Option<Step>, PortError> {
        self.write(|work| {
            let Some(id) = next_step(work, account, now)? else {
                return Ok(None);
            };
            work.prepare_cached(
                "UPDATE steps SET state = 'sent', attempts = attempts + 1 WHERE id = ?1",
            )?
            .execute([id])?;
            work.prepare_cached(
                "UPDATE jobs SET state = 'running' WHERE id = (SELECT job FROM steps WHERE id = ?1)",
            )?
            .execute([id])?;
            Ok(steps(work, &format!("{STEP} WHERE id = ?1"), [id])?.pop())
        })
    }

    fn depart(&self, step: StepId, departure: &Departure) -> Result<(), PortError> {
        self.write(|work| {
            let is_first = work
                .prepare_cached(
                    "UPDATE steps SET went_out = 1, target_next = ?2
                     WHERE id = ?1 AND went_out = 0",
                )?
                .execute(params![step.0, departure.target_next])?
                > 0;
            if !is_first {
                return Ok(());
            }
            let mut note = work.prepare_cached(
                "UPDATE step_items SET size = ?3, arrived_at = ?4 WHERE step = ?1 AND position = ?2",
            )?;
            for (position, build) in &departure.builds {
                let arrived = build.internal_date.map(Time);
                note.execute(params![step.0, *position as i64, build.size, arrived])?;
            }
            Ok(())
        })
    }

    fn finish(&self, step: StepId, result: &StepResult) -> Result<(), PortError> {
        self.write(|work| {
            let job: Option<i64> = work
                .query_row(
                    "UPDATE steps SET state = ?2, uid_validity_after = ?3, error = ?4
                     WHERE id = ?1 AND state = 'sent' RETURNING job",
                    params![
                        step.0,
                        Word(result.state),
                        result.uid_validity_after,
                        result.error
                    ],
                    |row| row.get(0),
                )
                .optional()?;
            // Told a second time, it changes nothing.
            let Some(job) = job else {
                return Ok(());
            };
            let mut set = work.prepare_cached(
                "UPDATE step_items SET outcome = ?3, uid_after = ?4
                 WHERE step = ?1 AND position = ?2 AND outcome = 'waiting'",
            )?;
            let mut ended = Vec::with_capacity(result.items.len());
            for (position, (outcome, uid)) in result.items.iter().enumerate() {
                let values = params![step.0, position as i64, Word(outcome), uid];
                if set.execute(values)? > 0 {
                    ended.push(*outcome);
                }
            }
            count(work, job, ended.into_iter())?;
            close(work, job)
        })
    }

    fn postpone(&self, step: StepId, until: DateTime<Utc>, error: &str) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE steps SET state = 'waiting', not_before = ?2, error = ?3
                 WHERE id = ?1 AND state = 'sent'",
                params![step.0, Time(until), error],
            )?;
            Ok(())
        })
    }

    fn interrupted(&self) -> Result<Vec<Step>, PortError> {
        self.read(|work| {
            let sent = format!("{STEP} WHERE state = 'sent' ORDER BY id");
            Ok(steps(work, &sent, [])?)
        })
    }

    fn cancellable(&self, job: JobId) -> Result<Vec<StepId>, PortError> {
        self.read(|work| {
            let sql = format!("SELECT id FROM steps WHERE job = ?1 AND {CANCELLABLE} ORDER BY id");
            let mut find = work.prepare_cached(&sql)?;
            let found = find.query_map([job.0], |row| row.get(0).map(StepId))?;
            Ok(found.collect::<Result<_, _>>()?)
        })
    }

    fn cancel(&self, job: JobId) -> Result<bool, PortError> {
        self.write(|work| {
            work.execute(
                &format!("UPDATE steps SET state = 'cancelled' WHERE job = ?1 AND {CANCELLABLE}"),
                [job.0],
            )?;
            let went_out: i64 = work.query_row(
                "SELECT COUNT(*) FROM steps WHERE job = ?1 AND state <> 'cancelled'",
                [job.0],
                |row| row.get(0),
            )?;
            // Steps that were dropped with age went out long ago, and a job
            // without steps did nothing.
            let has_steps: bool = work
                .prepare("SELECT 1 FROM steps WHERE job = ?1")?
                .exists([job.0])?;
            if went_out == 0 && has_steps {
                work.execute("UPDATE jobs SET state = 'cancelled' WHERE id = ?1", [job.0])?;
                return Ok(true);
            }
            close(work, job.0)?;
            Ok(false)
        })
    }

    fn pause(&self, job: JobId, is_paused: bool) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE jobs SET is_paused = ?2 WHERE id = ?1",
                params![job.0, is_paused],
            )?;
            if !is_paused {
                // One that was never tried waits for the end of its hold.
                work.execute(
                    "UPDATE steps SET not_before = 0
                     WHERE job = ?1 AND state = 'waiting' AND attempts > 0",
                    [job.0],
                )?;
            }
            Ok(())
        })
    }

    fn job(&self, id: JobId) -> Result<Option<Job>, PortError> {
        self.read(|work| Ok(jobs(work, &format!("{JOB} WHERE j.id = ?1"), [id.0])?.pop()))
    }

    fn steps(&self, job: JobId) -> Result<Vec<Step>, PortError> {
        self.read(|work| {
            let all = format!("{STEP} WHERE job = ?1 ORDER BY id");
            Ok(steps(work, &all, [job.0])?)
        })
    }

    fn steps_about(&self, job: JobId, messages: &[MessageKey]) -> Result<Vec<Step>, PortError> {
        self.read(|work| Ok(steps_about(work, job, messages)?))
    }

    fn jobs(&self, since: DateTime<Utc>, limit: usize) -> Result<Vec<Job>, PortError> {
        self.read(|work| {
            let newest = format!("{JOB} WHERE j.at >= ?1 ORDER BY j.at DESC, j.id DESC LIMIT ?2");
            Ok(jobs(work, &newest, params![Time(since), limit as i64])?)
        })
    }

    fn unfinished(&self) -> Result<Vec<Job>, PortError> {
        self.read(|work| {
            let open = format!("{JOB} WHERE j.state IN ('waiting', 'running') ORDER BY j.id");
            Ok(jobs(work, &open, [])?)
        })
    }

    fn next_at(
        &self,
        account: &AccountId,
        now: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, PortError> {
        self.read(|work| Ok(next_at(work, account, now)?))
    }

    fn clean_up(&self, steps: DateTime<Utc>, jobs: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "DELETE FROM steps WHERE job IN (
                     SELECT id FROM jobs WHERE at < ?1 AND state IN ('done', 'cancelled'))",
                [Time(steps)],
            )?;
            work.execute(
                "DELETE FROM jobs WHERE at < ?1 AND state IN ('done', 'cancelled')",
                [Time(jobs)],
            )?;
            Ok(())
        })
    }
}

/// Adds outcomes to the numbers of a job.
fn count(
    work: &Connection,
    job: i64,
    outcomes: impl Iterator<Item = ItemOutcome>,
) -> rusqlite::Result<()> {
    let mut tally = JobTally::default();
    for outcome in outcomes {
        match outcome {
            ItemOutcome::Waiting => {}
            ItemOutcome::Done | ItemOutcome::Unchanged => tally.done += 1,
            ItemOutcome::Refused => tally.refused += 1,
            ItemOutcome::ChangedElsewhere | ItemOutcome::Gone => tally.elsewhere += 1,
            ItemOutcome::Ambiguous => tally.ambiguous += 1,
        }
    }
    work.prepare_cached(
        "UPDATE jobs SET done = done + ?2, refused = refused + ?3, elsewhere = elsewhere + ?4,
             ambiguous = ambiguous + ?5 WHERE id = ?1",
    )?
    .execute(params![
        job,
        tally.done,
        tally.refused,
        tally.elsewhere,
        tally.ambiguous
    ])?;
    Ok(())
}

/// A job has ended when no step is left.
fn close(work: &Connection, job: i64) -> Result<(), WorkError> {
    work.prepare_cached(
        "UPDATE jobs SET state = 'done' WHERE id = ?1 AND state <> 'cancelled' AND NOT EXISTS (
             SELECT 1 FROM steps WHERE job = ?1 AND state IN ('prepared', 'waiting', 'sent'))",
    )?
    .execute([job])?;
    Ok(())
}
