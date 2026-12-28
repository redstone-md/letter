//! The texts the user decided about: `Approvals`.

use chrono::{DateTime, Utc};
use letter_attention::{
    Approval, ApprovalId, Approvals, ApprovedText, DecisionId, NewApproval, NewDecision, Party,
    PortError, Target,
};
use rusqlite::{Connection, Params, Row, params};

use super::{
    columns::{Columns, Json, PartyName, Time},
    decisions::Decisions,
    names::Names,
};
use crate::{error::WorkError, store::WorkStore};

const SELECT: &str = "SELECT a.id, a.decision, a.party, a.content, a.trial_until, d.at, d.act
     FROM approvals a JOIN decisions d ON d.id = a.decision
     WHERE d.undone_at IS NULL AND (a.trial_until IS NULL OR a.trial_until > ?1)";

struct Texts<'a>(&'a Connection);

impl Texts<'_> {
    fn approve(&self, at: DateTime<Utc>, approval: &NewApproval) -> Result<DecisionId, WorkError> {
        let keys = approval.texts.iter().flat_map(|text| text.keys.clone());
        let decision = NewDecision {
            by: approval.by,
            act: approval.act,
            target: Target::Text(keys.collect()),
        };
        let id = Decisions(self.0).append(at, &decision)?;
        let is_known = self
            .0
            .prepare_cached("SELECT 1 FROM approvals WHERE decision = ?1")?
            .exists([id.0])?;
        if is_known {
            // The same act, written again after a crash.
            return Ok(id);
        }
        for text in &approval.texts {
            self.0.execute(
                "INSERT INTO approvals(decision, party, label, subject_mask, content, trial_until)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id.0,
                    PartyName::text(&approval.party),
                    text.label,
                    text.subject_mask,
                    Json(text),
                    approval.trial_until.map(Time),
                ],
            )?;
        }
        Ok(id)
    }

    fn of(&self, party: &Party, now: DateTime<Utc>) -> Result<Vec<Approval>, WorkError> {
        let names = Names(self.0).all_of(party)?;
        self.list(
            "AND a.party IN (SELECT value FROM json_each(?2))",
            params![Time(now), names],
        )
    }

    fn all(&self, now: DateTime<Utc>) -> Result<Vec<Approval>, WorkError> {
        self.list("", params![Time(now)])
    }

    fn list(&self, which: &str, asked: impl Params) -> Result<Vec<Approval>, WorkError> {
        let mut statement = self
            .0
            .prepare_cached(&format!("{SELECT} {which} ORDER BY a.decision DESC, a.id"))?;
        let mut rows = statement.query(asked)?;
        let mut approvals = Vec::new();
        while let Some(row) = rows.next()? {
            match read(row) {
                Ok(approval) => approvals.push(approval),
                // A text nobody can read makes nothing quiet, and must not
                // keep the mail of its sender from being placed.
                Err(error) => tracing::warn!(%error, "left out an approved text"),
            }
        }
        Ok(approvals)
    }
}

impl Approvals for WorkStore {
    fn approve(&self, at: DateTime<Utc>, approval: &NewApproval) -> Result<DecisionId, PortError> {
        self.write(|work| Texts(work).approve(at, approval))
    }

    fn approvals_of(&self, party: &Party, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError> {
        self.read(|work| Texts(work).of(party, now))
    }

    fn approvals(&self, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError> {
        self.read(|work| Texts(work).all(now))
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<Approval> {
    let Json(text) = row.get::<_, Json<ApprovedText>>("content")?;
    Ok(Approval {
        id: ApprovalId(row.get("id")?),
        decision: DecisionId(row.get("decision")?),
        at: row.time("at")?,
        act: row.word("act")?,
        party: row.party("party")?,
        text,
        trial_until: row.optional_time("trial_until")?,
    })
}
