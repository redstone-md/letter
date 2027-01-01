//! Cases that rules opened by mistake, as long as the user left them alone.

use chrono::{DateTime, Utc};
use letter_attention::{
    AlertState, Case, CaseChange, CaseId, CaseState, DeadlineBasis, MessageKey, PortError,
    ReasonValue, ReturnItem, Target,
};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    case_changes::CaseChanges,
    cases::Cases,
    columns::{Json, Word},
    returns::item_name,
};
use crate::{error::WorkError, store::WorkStore};

impl WorkStore {
    /// Removes the case that this message alone stands for, as if it had never
    /// been opened. One that the user has touched or was told of stays, and so
    /// does one that an answer or a trouble refers to. Returns which one it
    /// was, for `open_as`.
    pub fn withdraw_case(&self, message: &MessageKey) -> Result<Option<CaseId>, PortError> {
        self.write(|work| {
            let case = Cases(work).of(message)?;
            let Some(case) = case.filter(is_left_alone) else {
                return Ok(None);
            };
            if is_referred_to(work, case.id, message)? || was_told(work, case.id)? {
                return Ok(None);
            }
            // An alert that was dropped could not be asked for again.
            work.execute("DELETE FROM alerts WHERE case_id = ?1", [case.id.0])?;
            work.execute("DELETE FROM cases WHERE id = ?1", [case.id.0])?;
            Ok(Some(case.id))
        })
    }

    /// `apply` for a message whose case was withdrawn a moment ago. Opens it
    /// under the number that it had: the user may have it on his screen.
    pub fn open_as(
        &self,
        withdrawn: CaseId,
        message: &MessageKey,
        at: DateTime<Utc>,
        change: &CaseChange,
    ) -> Result<Option<CaseId>, PortError> {
        self.write(|work| CaseChanges(work).apply(message, at, change, Some(withdrawn)))
    }

    /// Takes this message out of the case that it alone stands for, which ends
    /// the case. Unlike `withdraw_case` it does so also when the user was told
    /// of the case, and the alert leaves with it.
    pub fn take_out(&self, message: &MessageKey) -> Result<bool, PortError> {
        self.write(|work| {
            let cases = Cases(work);
            let case = cases.of(message)?.filter(is_left_alone);
            let Some(case) = case else {
                return Ok(false);
            };
            if is_referred_to(work, case.id, message)? {
                return Ok(false);
            }
            cases.detach(message)?;
            Ok(true)
        })
    }

    /// Removes open cases without any mail and returns how many there were.
    pub fn drop_empty_cases(&self) -> Result<usize, PortError> {
        self.write(|work| {
            let cases = Cases(work);
            let empty = empty(work)?;
            empty.iter().try_for_each(|id| cases.drop_empty(*id))?;
            Ok(empty.len())
        })
    }
}

/// One mail that waits, without a choice or a date of the user.
fn is_left_alone(case: &Case) -> bool {
    let mut reasons = case.content.reasons.iter();
    let is_chosen = reasons.any(|reason| matches!(reason.value, ReasonValue::YouDecided { .. }));
    let due = case.content.due.as_ref();
    case.state == CaseState::NeedsMe
        && case.messages.len() == 1
        && !is_chosen
        && due.is_none_or(|due| due.basis != DeadlineBasis::SetByUser)
}

/// It has a name of the user, came back from Later or from Done, was decided
/// about once, itself or its mail, or an answer or a trouble belongs to it.
/// A decision that was taken back counts: the user wants to see it again.
fn is_referred_to(
    work: &Connection,
    case: CaseId,
    message: &MessageKey,
) -> Result<bool, WorkError> {
    let found = work
        .prepare_cached(
            "SELECT 1 FROM cases WHERE id = ?1 AND (is_renamed = 1 OR state_since <> opened_at)
             UNION ALL SELECT 1 FROM decisions WHERE target IN (?3, ?4)
             UNION ALL SELECT 1 FROM returns WHERE item = ?2
             UNION ALL SELECT 1 FROM incidents WHERE case_id = ?1
             UNION ALL SELECT 1 FROM outbox WHERE answers_case = ?1 LIMIT 1",
        )?
        .query_row(
            params![
                case.0,
                item_name(&ReturnItem::Case(case)),
                Json(&Target::Case(case)),
                Json(&Target::Mail(message.clone()))
            ],
            |_| Ok(()),
        )
        .optional()?;
    Ok(found.is_some())
}

/// Open cases that hold no mail. Nobody could open one.
fn empty(work: &Connection) -> Result<Vec<CaseId>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT id FROM cases WHERE state = ?1
         AND NOT EXISTS (SELECT 1 FROM case_messages WHERE case_id = cases.id)",
    )?;
    let ids = statement.query_map([Word(CaseState::NeedsMe)], |row| row.get(0).map(CaseId))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

fn was_told(work: &Connection, case: CaseId) -> Result<bool, WorkError> {
    let found = work
        .prepare_cached(
            "SELECT 1 FROM alerts
             WHERE case_id = ?1 AND (posted_at IS NOT NULL OR state <> ?2) LIMIT 1",
        )?
        .query_row(params![case.0, Word(AlertState::Due)], |_| Ok(()))
        .optional()?;
    Ok(found.is_some())
}
