//! What is known of senders: own objects, and which mail was seen from whom.

use rusqlite::Connection;

use super::{AddedWork, rows::Rows};
use crate::error::WorkError;

const NAMES: &str = "
    INSERT INTO main.names(name) SELECT name FROM stage.names WHERE 1 ORDER BY id
        ON CONFLICT DO NOTHING;
    -- To whom a name belongs after domains were joined here.
    INSERT INTO main.names(name) SELECT DISTINCT 'o:' || organisation
        FROM main.organisation_domains WHERE 1 ON CONFLICT DO NOTHING;
    CREATE TEMP TABLE same_names AS
        SELECT s.id AS old, m.id AS new, COALESCE(o.id, m.id) AS owner
        FROM stage.names s JOIN main.names m ON m.name = s.name
        LEFT JOIN main.organisation_domains d ON s.name LIKE 'o:%' AND d.domain = substr(s.name, 3)
        LEFT JOIN main.names o ON o.name = 'o:' || d.organisation;
    CREATE UNIQUE INDEX temp.same_names_old ON same_names(old);";

const NAME: &str = "(SELECT new FROM temp.same_names WHERE old = s.";
const OWNER: &str = "(SELECT owner FROM temp.same_names WHERE old = s.origin)";

/// Comes after the organisations, for they say to whom mail belongs.
pub(super) fn merge_senders(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    Rows {
        table: "objects",
        changed: &[],
        from: "WHERE 1 ORDER BY s.id",
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [])?;
    work.execute_batch(NAMES)?;
    let named = |column: &str| format!("{NAME}{column})");
    Rows {
        table: "texts",
        changed: &[("origin", &named("origin")), ("party", OWNER)],
        from: "WHERE 1 ORDER BY s.id",
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [])?;
    let last: i64 = work.query_row("SELECT COALESCE(MAX(id), 0) FROM observations", [], |row| {
        row.get(0)
    })?;
    added.mails = Rows {
        table: "observations",
        changed: &[
            ("origin", &named("origin")),
            ("party", OWNER),
            ("address", &named("address")),
        ],
        from: "WHERE 1 ORDER BY s.id",
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [])?;
    merge_seen(work, last, &named("recipient"))?;
    work.execute_batch(
        "INSERT INTO main.read_back SELECT * FROM stage.read_back WHERE 1
             ON CONFLICT(account) DO UPDATE SET date = MIN(date, excluded.date);
         DROP TABLE temp.same_names;",
    )?;
    added.kept = work.execute(
        "INSERT INTO main.kept(message, size, is_complete, server_deletes_at, release_at, source)
             SELECT message, size, is_complete, server_deletes_at, release_at, source
             FROM stage.kept WHERE 1 ORDER BY id
             ON CONFLICT(message) DO UPDATE SET size = excluded.size,
                 is_complete = excluded.is_complete, source = excluded.source
             WHERE (excluded.is_complete, excluded.size) > (is_complete, size)",
        [],
    )?;
    Ok(())
}

/// Only for mail that was not seen here before: `last` was the last of that.
fn merge_seen(work: &Connection, last: i64, recipient: &str) -> Result<(), WorkError> {
    const SEEN: &str = "JOIN stage.observations o ON o.id = s.observation
        JOIN main.observations m ON m.message = o.message";
    Rows {
        table: "observed_texts",
        changed: &[("text", "t.id"), ("observation", "m.id")],
        from: &format!(
            "{SEEN} JOIN stage.texts w ON w.id = s.text JOIN main.texts t ON t.key = w.key
             WHERE m.id > ?1"
        ),
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [last])?;
    Rows {
        table: "written",
        changed: &[("recipient", recipient), ("observation", "m.id")],
        from: &format!("{SEEN} WHERE m.id > ?1"),
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [last])?;
    Ok(())
}
