//! Decisions with their approvals, and what the user was told.

use rusqlite::Connection;

use super::{
    AddedWork,
    rows::{Rows, highest, number_new},
};
use crate::error::WorkError;

/// The target under the number that a case has here.
const TARGET: &str = "CASE WHEN s.target ->> '$.case' IS NULL THEN s.target
    ELSE (SELECT json_object('case', new) FROM temp.numbers
          WHERE kind = 'cases' AND old = s.target ->> '$.case') END";

pub(super) fn merge_decisions(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    work.execute_batch(&format!(
        "INSERT INTO temp.numbers
             SELECT 'decisions', s.id, MIN(m.id), 'known' FROM stage.decisions s
             JOIN main.decisions m ON m.target = {TARGET}
                 AND m.at = s.at AND m.by = s.by AND m.act = s.act
             GROUP BY s.id;
         UPDATE main.decisions SET undone_at = s.undone_at
             FROM stage.decisions s JOIN temp.numbers n ON n.kind = 'decisions' AND n.old = s.id
             WHERE decisions.id = n.new AND decisions.undone_at IS NULL
                 AND s.undone_at IS NOT NULL;"
    ))?;
    let former: i64 = work.query_row(&format!("SELECT {}", highest("decisions")), [], |row| {
        row.get(0)
    })?;
    added.decisions = number_new(work, "decisions", "1")?;
    // The latest number counts for a target. What was decided here later must
    // not be overruled by an older word that arrives now.
    let undone = format!(
        "COALESCE(s.undone_at, (SELECT MIN(m.at) FROM main.decisions m
             WHERE m.target = {TARGET} AND m.at > s.at AND m.undone_at IS NULL AND m.id <= ?1))"
    );
    Rows {
        table: "decisions",
        changed: &[("id", "n.new"), ("target", TARGET), ("undone_at", &undone)],
        from: "JOIN temp.numbers n ON n.kind = 'decisions' AND n.old = s.id
               WHERE n.way = 'new' ORDER BY n.new",
        conflict: "",
    }
    .add(work, [former])?;
    let belonging = |table| {
        Rows {
            table,
            changed: &[("decision", "n.new")],
            from: "JOIN temp.numbers n ON n.kind = 'decisions' AND n.old = s.decision
                   WHERE n.way = 'new' ORDER BY n.new",
            conflict: "",
        }
        .add(work, [])
    };
    belonging("decision_texts")?;
    added.approvals = belonging("approvals")?;
    merge_alerts(work)?;
    merge_incidents(work)
}

/// What was not shown over there is not shown here either: the case and its
/// date came along, and an alert about an old mail would only startle.
fn merge_alerts(work: &Connection) -> Result<(), WorkError> {
    const CASE: &str = "(SELECT new FROM temp.numbers WHERE kind = 'cases' AND old = s.case_id)";
    number_new(
        work,
        "alerts",
        "s.mark NOT IN (SELECT mark FROM main.alerts)",
    )?;
    Rows {
        table: "alerts",
        changed: &[
            ("id", "n.new"),
            ("case_id", CASE),
            (
                "state",
                "CASE s.state WHEN 'due' THEN 'dropped' ELSE s.state END",
            ),
        ],
        from: "JOIN temp.numbers n ON n.kind = 'alerts' AND n.old = s.id WHERE 1 ORDER BY n.new",
        conflict: "",
    }
    .add(work, [])?;
    Rows {
        table: "alert_messages",
        changed: &[("alert", "n.new")],
        from: "JOIN temp.numbers n ON n.kind = 'alerts' AND n.old = s.alert WHERE 1",
        conflict: "",
    }
    .add(work, [])?;
    Rows {
        table: "incidents",
        changed: &[("case_id", CASE)],
        from: "WHERE 1",
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [])?;
    Ok(())
}

fn merge_incidents(work: &Connection) -> Result<(), WorkError> {
    for table in ["state_notices", "incident_limits", "access_log"] {
        Rows {
            table,
            changed: &[],
            from: "WHERE 1",
            conflict: "ON CONFLICT DO NOTHING",
        }
        .add(work, [])?;
    }
    Ok(())
}
