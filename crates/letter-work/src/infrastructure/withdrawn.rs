//! Cases that should not have been opened.

use letter_attention::{AlertState, CaseState, MessageKey, PortError, ReasonValue, ReturnItem};
use rusqlite::{OptionalExtension, params};

use super::{cases::Cases, columns::Word, returns::item_name};
use crate::store::WorkStore;

impl WorkStore {
    /// Removes the case that this message alone stands for, as if it had never
    /// been opened. One that the user has touched or was told of stays, and so
    /// does one that an answer or a trouble refers to.
    pub fn withdraw_case(&self, message: &MessageKey) -> Result<bool, PortError> {
        self.write(|work| {
            let cases = Cases(work);
            let Some(case) = cases.of(message)? else {
                return Ok(false);
            };
            let mut reasons = case.content.reasons.iter();
            let is_chosen =
                reasons.any(|reason| matches!(reason.value, ReasonValue::YouDecided { .. }));
            if case.state != CaseState::NeedsMe || case.messages.len() != 1 || is_chosen {
                return Ok(false);
            }
            let is_used = work
                .prepare_cached(
                    "SELECT 1 FROM cases WHERE id = ?1 AND is_renamed = 1
                     UNION ALL SELECT 1 FROM alerts
                         WHERE case_id = ?1 AND (posted_at IS NOT NULL OR state <> ?2)
                     UNION ALL SELECT 1 FROM returns WHERE item = ?3
                     UNION ALL SELECT 1 FROM incidents WHERE case_id = ?1
                     UNION ALL SELECT 1 FROM outbox WHERE answers_case = ?1 LIMIT 1",
                )?
                .query_row(
                    params![
                        case.id.0,
                        Word(AlertState::Due),
                        item_name(&ReturnItem::Case(case.id))
                    ],
                    |_| Ok(()),
                )
                .optional()?;
            if is_used.is_some() {
                return Ok(false);
            }
            // An alert that was dropped could not be asked for again.
            work.execute("DELETE FROM alerts WHERE case_id = ?1", [case.id.0])?;
            work.execute("DELETE FROM cases WHERE id = ?1", [case.id.0])?;
            Ok(true)
        })
    }
}
