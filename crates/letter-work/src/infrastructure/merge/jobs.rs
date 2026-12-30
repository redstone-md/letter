//! Marks and moves that were made over there, so that they can be undone here.
//! None of them is unfinished: `foreign` cancelled those.

use rusqlite::{Connection, OptionalExtension, params};

use super::rows::{Rows, number_new};
use crate::error::WorkError;

/// The program writes the numbers of the decisions behind a job into its
/// reason: "decided 12 13".
const DECIDED: &str = "decided ";

const REASON: &str = "COALESCE((SELECT reason FROM temp.reasons WHERE job = s.id), s.reason)";

pub(super) fn merge_jobs(work: &Connection) -> Result<(), WorkError> {
    note_reasons(work)?;
    work.execute(
        &format!(
            "INSERT INTO temp.numbers
             SELECT 'jobs', s.id, MIN(m.id), 'known' FROM stage.jobs s
             JOIN main.jobs m ON m.at = s.at AND m.origin = s.origin AND m.change = s.change
                 AND m.reason = {REASON}
             GROUP BY s.id"
        ),
        [],
    )?;
    number_new(work, "jobs", "1")?;
    Rows {
        table: "jobs",
        changed: &[
            ("id", "n.new"),
            ("reason", REASON),
            (
                "undo_of",
                // A job that was undone here as well keeps that undo.
                "(SELECT u.new FROM temp.numbers u WHERE u.kind = 'jobs' AND u.old = s.undo_of
                     AND NOT EXISTS (SELECT 1 FROM main.jobs m
                         WHERE m.undo_of = u.new AND m.state <> 'cancelled'))",
            ),
        ],
        from: "JOIN temp.numbers n ON n.kind = 'jobs' AND n.old = s.id
               WHERE n.way = 'new' ORDER BY n.new",
        conflict: "",
    }
    .add(work, [])?;
    number_new(
        work,
        "steps",
        "s.job IN (SELECT old FROM temp.numbers WHERE kind = 'jobs' AND way = 'new')",
    )?;
    Rows {
        table: "steps",
        changed: &[
            ("id", "n.new"),
            (
                "job",
                "(SELECT new FROM temp.numbers WHERE kind = 'jobs' AND old = s.job)",
            ),
        ],
        from: "JOIN temp.numbers n ON n.kind = 'steps' AND n.old = s.id WHERE 1 ORDER BY n.new",
        conflict: "",
    }
    .add(work, [])?;
    Rows {
        table: "step_items",
        changed: &[("step", "n.new")],
        from: "JOIN temp.numbers n ON n.kind = 'steps' AND n.old = s.step WHERE 1",
        conflict: "",
    }
    .add(work, [])?;
    Ok(work.execute_batch("DROP TABLE temp.reasons")?)
}

/// The reasons with the numbers that the decisions have here.
fn note_reasons(work: &Connection) -> Result<(), WorkError> {
    work.execute_batch("CREATE TEMP TABLE reasons(job INTEGER PRIMARY KEY, reason TEXT NOT NULL)")?;
    let mut find =
        work.prepare("SELECT new FROM temp.numbers WHERE kind = 'decisions' AND old = ?1")?;
    let mut note = work.prepare("INSERT INTO temp.reasons VALUES(?1, ?2)")?;
    let mut statement =
        work.prepare("SELECT id, reason FROM stage.jobs WHERE substr(reason, 1, 8) = ?1")?;
    let mut rows = statement.query([DECIDED])?;
    while let Some(row) = rows.next()? {
        let reason: String = row.get(1)?;
        let mut numbers = Vec::new();
        for old in reason
            .split(' ')
            .filter_map(|word| word.parse::<i64>().ok())
        {
            let new: Option<i64> = find.query_row([old], |row| row.get(0)).optional()?;
            numbers.extend(new.map(|new| new.to_string()));
        }
        let reason = format!("{DECIDED}{}", numbers.join(" "));
        note.execute(params![row.get::<_, i64>(0)?, reason])?;
    }
    Ok(())
}
