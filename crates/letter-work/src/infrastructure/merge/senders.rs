//! What is known of senders: organisations, own objects, and which mail was
//! seen from whom.

use letter_attention::{AnswerWay, OrganisationId, Party};
use rusqlite::{Connection, params};

use super::{AddedWork, rows::Rows};
use crate::{
    error::WorkError,
    infrastructure::{columns::Word, names::Names, organisations::Organisations},
};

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

pub(super) fn merge_senders(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    merge_organisations(work, added)?;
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
    Rows {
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
         INSERT INTO main.kept(message, size, is_complete, server_deletes_at, release_at, source)
             SELECT message, size, is_complete, server_deletes_at, release_at, source
             FROM stage.kept WHERE 1 ORDER BY id
             ON CONFLICT(message) DO UPDATE SET size = excluded.size,
                 is_complete = excluded.is_complete, source = excluded.source
             WHERE (excluded.is_complete, excluded.size) > (is_complete, size);
         DROP TABLE temp.same_names;",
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

/// Before everything else, for they say to whom mail belongs. What was said here
/// stays; what was said only over there is added.
fn merge_organisations(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    let mut statement = work.prepare("SELECT id FROM stage.organisations ORDER BY id")?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let count = "SELECT COUNT(*) FROM main.organisations";
    let before: u32 = work.query_row(count, [], |row| row.get(0))?;
    for id in ids {
        let own = OrganisationId::new(&id);
        let is_new = !work
            .prepare_cached("SELECT 1 FROM main.organisation_domains WHERE domain = ?1")?
            .exists([own.as_str()])?;
        let organisations = Organisations(work);
        organisations.join(&own, own.as_str())?;
        let owner = Names(work).owner(&Party::Organisation(own))?;
        let owner = owner.trim_start_matches("o:");
        work.prepare_cached(
            "UPDATE main.organisations SET
                 name = CASE WHEN ?3 THEN s.name ELSE organisations.name END,
                 is_important = MAX(organisations.is_important, s.is_important),
                 may_wake = MAX(organisations.may_wake, s.may_wake),
                 sends_infrastructure =
                     MAX(organisations.sends_infrastructure, s.sends_infrastructure),
                 panel = COALESCE(organisations.panel, s.panel),
                 answer_way = CASE organisations.answer_way WHEN ?4
                     THEN s.answer_way ELSE organisations.answer_way END
             FROM stage.organisations s WHERE s.id = ?2 AND organisations.id = ?1",
        )?
        .execute(params![owner, id, is_new, Word(AnswerWay::Unknown)])?;
        for domain in standing_alone(work, &id)? {
            organisations.join(&OrganisationId::new(owner), &domain)?;
        }
    }
    let after: u32 = work.query_row(count, [], |row| row.get(0))?;
    added.organisations = usize::try_from(after.saturating_sub(before)).unwrap_or(usize::MAX);
    Ok(())
}

/// The domains of an organisation over there that the user joined with nothing
/// here.
fn standing_alone(work: &Connection, id: &str) -> Result<Vec<String>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT domain FROM stage.organisation_domains s WHERE organisation = ?1
             AND NOT EXISTS (SELECT 1 FROM main.organisation_domains m
                 WHERE m.domain = s.domain AND (m.organisation <> m.domain
                     OR 1 < (SELECT COUNT(*) FROM main.organisation_domains o
                             WHERE o.organisation = m.organisation)))
         ORDER BY domain",
    )?;
    let domains = statement.query_map([id], |row| row.get(0))?;
    Ok(domains.collect::<Result<_, _>>()?)
}
