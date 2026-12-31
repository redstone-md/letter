//! What a case knows from its messages: the date, the objects, the reasons.

use chrono::{DateTime, Utc};
use letter_attention::{CaseId, Deadline, DeadlineBasis, OwnObject, Reason, ReasonValue, Rule};
use rusqlite::{Connection, params};

use super::columns::{Json, Lenient, Time, Word};
use crate::error::WorkError;

pub(super) struct CaseFacts<'a>(pub &'a Connection);

impl CaseFacts<'_> {
    /// The words of the newest reminder, unless the user chose his own.
    pub fn change_title(
        &self,
        id: CaseId,
        is_latest: bool,
        title: Option<&str>,
    ) -> Result<(), WorkError> {
        self.0.execute(
            "UPDATE cases SET title = ?2 WHERE id = ?1 AND ?2 IS NOT NULL AND ?3
                 AND is_renamed = 0",
            params![id.0, title, is_latest],
        )?;
        Ok(())
    }

    /// The newest word counts, or the nearest date where the rules say so. A
    /// date the user set gives way only to a newer message.
    pub fn change_due(
        &self,
        id: CaseId,
        at: DateTime<Utc>,
        due: Option<&Deadline>,
        is_nearer: bool,
    ) -> Result<(), WorkError> {
        let Some(due) = due else {
            return Ok(());
        };
        let is_by_user = due.basis == DeadlineBasis::SetByUser;
        self.0.execute(
            "UPDATE cases SET due = ?2, due_from = ?3, has_countdown = has_countdown OR ?4
             WHERE id = ?1 AND (due IS NULL OR due_from < ?3 OR ?4 OR ((due_from = ?3 OR ?5)
                 AND json_extract(due, '$.basis') IS NOT 'set_by_user'))",
            params![id.0, Json(due), Time(at), is_by_user, is_nearer],
        )?;
        Ok(())
    }

    pub fn add_objects(&self, id: CaseId, objects: &[OwnObject]) -> Result<(), WorkError> {
        for object in objects {
            self.0.execute(
                "INSERT INTO case_objects(case_id, kind, value) VALUES(?1, ?2, ?3)
                 ON CONFLICT DO NOTHING",
                params![id.0, Word(object.kind), object.value],
            )?;
        }
        Ok(())
    }

    /// The reasons of the latest message lead; earlier ones stay behind them,
    /// so a loss is not forgotten because a question followed. A doubt about
    /// the sender, or about text that was not read, lasts only until the
    /// latest message has none.
    pub fn add_reasons(
        &self,
        id: CaseId,
        is_latest: bool,
        reasons: &[Reason],
    ) -> Result<(), WorkError> {
        if reasons.is_empty() {
            return Ok(());
        }
        let Lenient::<Reason>(mut standing) =
            self.0
                .query_row("SELECT reasons FROM cases WHERE id = ?1", [id.0], |row| {
                    row.get(0)
                })?;
        let (first, second) = if is_latest {
            standing.retain(|reason| {
                reason.rule != Rule::Sender && !matches!(reason.value, ReasonValue::NotRead(_))
            });
            (reasons, standing.as_slice())
        } else {
            (standing.as_slice(), reasons)
        };
        let mut all = first.to_vec();
        for reason in second {
            if !first.iter().any(|known| known.rule == reason.rule) {
                all.push(reason.clone());
            }
        }
        self.0.execute(
            "UPDATE cases SET reasons = ?2 WHERE id = ?1",
            params![id.0, Json(all)],
        )?;
        Ok(())
    }
}
