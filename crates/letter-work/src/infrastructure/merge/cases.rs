//! Cases with their messages, their dates and their waits. Both computers read
//! the same mail, so a case is the same when it has a message in common.

use rusqlite::Connection;

use super::{
    AddedWork,
    rows::{Rows, begin_numbers, highest, number_new},
};
use crate::error::WorkError;

/// The case here with the most messages of the one over there.
const FIND_KNOWN: &str = "INSERT INTO temp.numbers
    SELECT 'cases', old, new, 'known' FROM (
        SELECT s.case_id AS old, m.case_id AS new, row_number() OVER (
            PARTITION BY s.case_id ORDER BY COUNT(*) DESC, m.case_id) AS place
        FROM stage.case_messages s JOIN main.case_messages m ON m.message = s.message
        GROUP BY s.case_id, m.case_id)
    WHERE place = 1";

/// The later change of a state counts. A case that was closed over there stays
/// open when mail came here after that.
const FIND_TAKEN: &str = "UPDATE temp.numbers SET way = 'taken'
    WHERE kind = 'cases' AND way = 'known' AND EXISTS (
        SELECT 1 FROM stage.cases s JOIN main.cases m ON m.id = new
        WHERE s.id = old AND s.state <> m.state AND s.state_since > m.state_since
            AND (s.state <> 'done' OR NOT EXISTS (
                SELECT 1 FROM main.case_messages c
                WHERE c.case_id = m.id AND c.at > s.state_since)))";

/// Decisions and alerts name cases that are gone. The number of such a case
/// must not become the one of a case that lives here. A second import finds
/// it by the same line.
const FIND_GONE: &str = "INSERT INTO temp.numbers
    SELECT 'cases', old, MIN(new), 'gone' FROM (
        SELECT s.case_id AS old, m.case_id AS new
        FROM stage.alerts s JOIN main.alerts m ON m.mark = s.mark
        UNION ALL
        SELECT s.case_id, m.case_id
        FROM stage.incidents s JOIN main.incidents m ON m.started_by = s.started_by
        UNION ALL
        SELECT s.target ->> '$.case', m.target ->> '$.case'
        FROM stage.decisions s
        JOIN main.decisions m ON m.at = s.at AND m.by = s.by AND m.act = s.act
        WHERE s.target ->> '$.case' IS NOT NULL)
    WHERE old IS NOT NULL AND new IS NOT NULL
        AND old NOT IN (SELECT old FROM temp.numbers WHERE kind = 'cases')
        AND new NOT IN (SELECT id FROM main.cases)
    GROUP BY old";

const NAMED: &str = "SELECT case_id AS old FROM stage.alerts
    UNION SELECT case_id FROM stage.incidents
    UNION SELECT target ->> '$.case' FROM stage.decisions
    UNION SELECT CAST(substr(item, 6) AS INTEGER) FROM stage.returns WHERE item LIKE 'case:%'
    UNION SELECT answers_case FROM stage.outbox";

/// The state and what ends with it, for the cases whose later word came.
const TAKE_STATES: &str = "
    UPDATE main.returns SET returned_at = MAX(put_away_at, s.state_since)
        FROM stage.cases s JOIN temp.numbers n ON n.kind = 'cases' AND n.old = s.id
        WHERE n.way = 'taken' AND item = 'case:' || n.new AND returned_at IS NULL;
    UPDATE main.cases SET state = s.state, state_since = s.state_since,
            closed_at = s.closed_at, closed_by = s.closed_by, is_said_closed = s.is_said_closed
        FROM stage.cases s JOIN temp.numbers n ON n.kind = 'cases' AND n.old = s.id
        WHERE n.way = 'taken' AND cases.id = n.new;
    UPDATE main.cases SET title = s.title, is_renamed = 1
        FROM stage.cases s JOIN temp.numbers n ON n.kind = 'cases' AND n.old = s.id
        WHERE n.way IN ('known', 'taken') AND cases.id = n.new
            AND s.is_renamed = 1 AND cases.is_renamed = 0;
    UPDATE main.cases SET due = s.due, due_from = s.due_from, has_countdown = s.has_countdown
        FROM stage.cases s JOIN temp.numbers n ON n.kind = 'cases' AND n.old = s.id
        WHERE n.way IN ('known', 'taken') AND cases.id = n.new
            AND s.due ->> '$.basis' = 'set_by_user'
            AND cases.due ->> '$.basis' IS NOT 'set_by_user'";

pub(super) fn merge_cases(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    begin_numbers(work)?;
    work.execute(FIND_KNOWN, [])?;
    added.continued_cases = work.execute(FIND_TAKEN, [])?;
    added.cases = number_new(work, "cases", "1")?;
    work.execute(FIND_GONE, [])?;
    reserve_gone(work)?;
    work.execute_batch(TAKE_STATES)?;
    Rows {
        table: "cases",
        changed: &[("id", "n.new")],
        from: "JOIN temp.numbers n ON n.kind = 'cases' AND n.old = s.id
               WHERE n.way = 'new' ORDER BY n.new",
        conflict: "",
    }
    .add(work, [])?;
    for table in ["case_messages", "case_objects"] {
        Rows {
            table,
            changed: &[("case_id", "n.new")],
            from: "JOIN temp.numbers n ON n.kind = 'cases' AND n.old = s.case_id
                   WHERE 1 ORDER BY s.case_id",
            conflict: "ON CONFLICT DO NOTHING",
        }
        .add(work, [])?;
    }
    add_returns(work)
}

/// The numbers stay reserved, or a case opened later would get the history of
/// one that it has nothing to do with.
fn reserve_gone(work: &Connection) -> Result<(), WorkError> {
    work.execute(
        &format!(
            "INSERT INTO temp.numbers
             SELECT 'cases', old, (SELECT MAX({highest},
                     COALESCE((SELECT MAX(new) FROM temp.numbers WHERE kind = 'cases'), 0)))
                 + row_number() OVER (ORDER BY old), 'gone'
             FROM ({NAMED}) WHERE old IS NOT NULL
                 AND old NOT IN (SELECT old FROM temp.numbers WHERE kind = 'cases')",
            highest = highest("cases"),
        ),
        [],
    )?;
    let top: Option<i64> = work.query_row(
        "SELECT MAX(new) FROM temp.numbers WHERE kind = 'cases'",
        [],
        |row| row.get(0),
    )?;
    let Some(top) = top else { return Ok(()) };
    let raised = work.execute(
        "UPDATE main.sqlite_sequence SET seq = MAX(seq, ?1) WHERE name = 'cases'",
        [top],
    )?;
    if raised == 0 {
        work.execute(
            "INSERT INTO main.sqlite_sequence(name, seq) VALUES('cases', ?1)",
            [top],
        )?;
    }
    Ok(())
}

/// Something waits here only when its case came with that state, or when it is
/// a mail that was not put away again since.
fn add_returns(work: &Connection) -> Result<(), WorkError> {
    const ITEM: &str = "CASE WHEN s.item LIKE 'case:%' THEN 'case:' || n.new ELSE s.item END";
    let from = format!(
        "LEFT JOIN temp.numbers n ON n.kind = 'cases' AND s.item LIKE 'case:%'
             AND n.old = CAST(substr(s.item, 6) AS INTEGER)
         WHERE NOT EXISTS (SELECT 1 FROM main.returns m
                 WHERE m.item = {ITEM} AND m.put_away_at = s.put_away_at)
             AND (s.returned_at IS NOT NULL OR n.way IN ('new', 'taken')
                 OR s.item LIKE 'mail:%' AND NOT EXISTS (SELECT 1 FROM main.returns m
                     WHERE m.item = s.item AND m.put_away_at > s.put_away_at))
         ORDER BY s.id"
    );
    Rows {
        table: "returns",
        changed: &[("item", ITEM)],
        from: &from,
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [])?;
    Ok(())
}
