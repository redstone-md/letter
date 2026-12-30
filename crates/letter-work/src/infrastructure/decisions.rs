//! The decisions of `Ledger`.

use chrono::{DateTime, Utc};
use letter_attention::{
    Decision, DecisionId, NewDecision, OrganisationId, Party, PortError, Target,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{
    columns::{Columns, Json, Time, Word},
    names::Names,
};
use crate::{error::WorkError, store::WorkStore};

const SELECT: &str = "SELECT id, at, by, act, target, undone_at FROM decisions";

impl WorkStore {
    /// `Ledger::decide` for many at once: all of them stand, or none.
    pub fn decide_together(
        &self,
        at: DateTime<Utc>,
        decisions: &[NewDecision],
    ) -> Result<Vec<DecisionId>, PortError> {
        self.write(|work| {
            let each = decisions.iter().map(|one| Decisions(work).append(at, one));
            each.collect()
        })
    }

    /// `Ledger::undo` for many at once.
    pub fn undo_together(&self, ids: &[DecisionId], at: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| ids.iter().try_for_each(|id| Decisions(work).undo(*id, at)))
    }
}

pub(super) struct Decisions<'a>(pub &'a Connection);

impl Decisions<'_> {
    pub fn append(
        &self,
        at: DateTime<Utc>,
        decision: &NewDecision,
    ) -> Result<DecisionId, WorkError> {
        let target = canonical(&decision.target);
        let repeated: Option<i64> = self
            .0
            .query_row(
                "SELECT id FROM (SELECT * FROM decisions WHERE target = ?1
                     ORDER BY id DESC LIMIT 1)
                 WHERE at = ?2 AND by = ?3 AND act = ?4 AND undone_at IS NULL",
                params![
                    Json(&target),
                    Time(at),
                    Word(decision.by),
                    Word(decision.act)
                ],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = repeated {
            return Ok(DecisionId(id));
        }
        self.0.execute(
            "INSERT INTO decisions(at, by, act, target) VALUES(?1, ?2, ?3, ?4)",
            params![
                Time(at),
                Word(decision.by),
                Word(decision.act),
                Json(&target)
            ],
        )?;
        let id = self.0.last_insert_rowid();
        if let Target::Text(keys) = &target {
            for key in keys {
                self.0.execute(
                    "INSERT INTO decision_texts(text, decision) VALUES(?1, ?2)",
                    params![key.0, id],
                )?;
            }
        }
        Ok(DecisionId(id))
    }

    pub fn undo(&self, id: DecisionId, at: DateTime<Utc>) -> Result<(), WorkError> {
        let changed = self.0.execute(
            "UPDATE decisions SET undone_at = COALESCE(undone_at, ?2) WHERE id = ?1",
            params![id.0, Time(at)],
        )?;
        if changed == 0 {
            return Err(WorkError::NotFound(format!("decision {}", id.0)));
        }
        Ok(())
    }

    pub fn by_id(&self, id: DecisionId) -> Result<Option<Decision>, WorkError> {
        let mut statement = self.0.prepare_cached(&format!("{SELECT} WHERE id = ?1"))?;
        Ok(statement.query_row([id.0], read).optional()?)
    }

    pub fn latest(&self, target: &Target) -> Result<Option<Decision>, WorkError> {
        // What was decided about an organisation before it was joined with
        // another one still counts.
        let targets = match target {
            Target::Organisation(id) => {
                let Json(names) = Names(self.0).all_of(&Party::Organisation(id.clone()))?;
                let domains = names.iter().filter_map(|name| name.strip_prefix("o:"));
                domains
                    .map(|domain| Target::Organisation(OrganisationId::new(domain)))
                    .collect()
            }
            other => vec![canonical(other)],
        };
        let mut latest: Option<Decision> = None;
        for target in targets {
            let found = self
                .0
                .prepare_cached(&format!(
                    "{SELECT} WHERE target = ?1 AND undone_at IS NULL ORDER BY id DESC LIMIT 1"
                ))?
                .query_row([Json(&target)], read)
                .optional()?;
            latest = latest.into_iter().chain(found).max_by_key(|found| found.id);
        }
        Ok(latest)
    }

    pub fn about_texts_of(&self, party: &Party) -> Result<Vec<Decision>, WorkError> {
        let names = Names(self.0);
        let Some(party) = names.find(&names.owner(party)?)? else {
            return Ok(Vec::new());
        };
        let mut statement = self.0.prepare_cached(&format!(
            "{SELECT} WHERE id IN (
                 SELECT MAX(d.id) FROM decisions d WHERE d.undone_at IS NULL AND d.target IN (
                     SELECT about.target FROM texts t
                     JOIN decision_texts dt ON dt.text = t.key
                     JOIN decisions about ON about.id = dt.decision
                     WHERE t.party = ?1)
                 GROUP BY d.target)
             ORDER BY id DESC"
        ))?;
        let decisions = statement.query_map([party], read)?;
        Ok(decisions.collect::<Result<_, _>>()?)
    }

    /// By the moment: older ones may have come from another computer later.
    pub fn journal(&self, limit: usize) -> Result<Vec<Decision>, WorkError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut statement = self
            .0
            .prepare_cached(&format!("{SELECT} ORDER BY at DESC, id DESC LIMIT ?1"))?;
        let decisions = statement.query_map([limit], read)?;
        Ok(decisions.collect::<Result<_, _>>()?)
    }
}

/// One spelling for each target, because it is compared as text. The order of
/// the alternatives says nothing.
fn canonical(target: &Target) -> Target {
    match target {
        Target::Text(keys) => {
            let mut keys = keys.clone();
            keys.sort_unstable();
            keys.dedup();
            Target::Text(keys)
        }
        Target::Sender(address) => Target::Sender(address.trim().to_lowercase()),
        Target::Domain(domain) => Target::Domain(OrganisationId::new(domain).as_str().to_owned()),
        other => other.clone(),
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<Decision> {
    let Json(target) = row.get("target")?;
    Ok(Decision {
        id: DecisionId(row.get("id")?),
        at: row.time("at")?,
        content: NewDecision {
            by: row.word("by")?,
            act: row.word("act")?,
            target,
        },
        undone_at: row.optional_time("undone_at")?,
    })
}
