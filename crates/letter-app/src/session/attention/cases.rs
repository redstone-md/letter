use std::cmp::Ordering;

use chrono::{DateTime, Utc};
use letter_attention::{Case, CaseState, ClosedBy, Ledger, MessageKey, Party, ReasonValue, Rule};
use letter_mail::{Exchange, MessageId};

use super::{
    super::attention_state::{CaseRow, DueTime},
    board::BoardReader,
};
use crate::{app::triage::Fault, shared::calendar::start_of};

impl BoardReader {
    pub(super) fn open_cases(&self, now: DateTime<Utc>) -> Result<Vec<CaseRow>, Fault> {
        let cases = self.work.cases(CaseState::NeedsMe, now)?;
        let mut rows = self.rows_of(cases, now)?;
        if let Some(start) = self.start {
            rows.retain(|row| start.keeps(row));
        }
        let tonight = end_of_today();
        rows.sort_by(|one, other| compare(one, other, tonight));
        Ok(rows)
    }

    /// Dimmed until midnight, the last one first.
    pub(super) fn closed_by_them(
        &self,
        now: DateTime<Utc>,
        midnight: DateTime<Utc>,
    ) -> Result<Vec<CaseRow>, Fault> {
        let mut cases = self.work.cases(CaseState::Done, midnight)?;
        cases.retain(|case| matches!(case.closed, Some((_, ClosedBy::Them))));
        cases.sort_by_key(|case| std::cmp::Reverse(case.closed.map(|(at, _)| at)));
        self.rows_of(cases, now)
    }

    fn rows_of(&self, cases: Vec<Case>, now: DateTime<Utc>) -> Result<Vec<CaseRow>, Fault> {
        cases
            .into_iter()
            .map(|case| self.row_of(case, now))
            .collect()
    }

    fn row_of(&self, case: Case, now: DateTime<Utc>) -> Result<CaseRow, Fault> {
        let due = due_time(&case, now);
        let came_back = self.came_back(&case)?;
        let mut accounts = Vec::new();
        let mut messages = Vec::new();
        let mut is_unread = false;
        let mut exchange = Exchange::default();
        for key in &case.messages {
            if !accounts.contains(key.account()) {
                accounts.push(key.account().clone());
            }
            if let Some(id) = self.here(key)? {
                messages.push(id);
                exchange = exchange.and(self.store.last_exchange(id)?);
            }
            is_unread |= self.store.unread_since(key)?.is_some();
        }
        let content = case.content;
        let panel = self.panel(&content.party)?;
        Ok(CaseRow {
            id: case.id,
            party: content.party,
            who: content.who,
            title: content.title,
            account: content.account,
            accounts,
            due,
            has_countdown: content.has_countdown,
            consequence: content.consequence,
            due_quote: content.due.map(|due| due.quote),
            answer_way: content.answer_way,
            panel,
            case_number: content.case_number,
            objects: content.objects,
            reasons: content.reasons,
            is_said_closed: case.is_said_closed,
            closed: case.closed,
            came_back,
            opened_at: case.opened_at,
            last_news_at: case.last_news_at,
            answered_at: exchange.answered_at(),
            messages,
            keys: case.messages,
            is_unread,
            is_just_found: false,
        })
    }

    /// The address of their panel, if the user saved one.
    pub(super) fn panel(&self, party: &Party) -> Result<Option<String>, Fault> {
        let Party::Organisation(id) = party else {
            return Ok(None);
        };
        let organisation = self.work.organisation(id.as_str())?;
        Ok(organisation.and_then(|organisation| organisation.panel))
    }

    /// One copy of a message, if any is here.
    pub(super) fn here(&self, key: &MessageKey) -> Result<Option<MessageId>, Fault> {
        Ok(self.store.ids_of(key)?.first().copied())
    }
}

/// Until when a case waits, seen from now.
pub(crate) fn due_time(case: &Case, now: DateTime<Utc>) -> DueTime {
    let content = &case.content;
    if let Some(due) = &content.due {
        return match due.at {
            Some(at) if at <= now => DueTime::Passed(at),
            Some(at) => DueTime::At {
                at,
                is_uncertain: due.is_uncertain || due.other_reading.is_some(),
            },
            None => DueTime::NotUnderstood,
        };
    }
    let has = |rule: Rule| content.reasons.iter().any(|reason| reason.rule == rule);
    let is_awaited = content
        .reasons
        .iter()
        .any(|reason| reason.value == ReasonValue::AwaitedAnswer);
    if content.consequence.is_some() || has(Rule::Loss) {
        DueTime::Today
    } else if is_awaited {
        DueTime::Awaited
    } else {
        DueTime::None
    }
}

/// Passed; the nearest date; a loss without a date as today; an answer that
/// was waited for; the rest, the oldest question first.
fn compare(one: &CaseRow, other: &CaseRow, tonight: DateTime<Utc>) -> Ordering {
    let rank = |row: &CaseRow| match row.due {
        DueTime::Passed(at) => (0, Some(at)),
        DueTime::At { at, .. } if at <= tonight => (1, Some(at)),
        DueTime::Today | DueTime::NotUnderstood => (2, None),
        DueTime::At { at, .. } => (3, Some(at)),
        DueTime::Awaited => (4, None),
        DueTime::None => (5, None),
    };
    rank(one)
        .cmp(&rank(other))
        .then_with(|| one.opened_at.cmp(&other.opened_at))
        .then_with(|| one.id.cmp(&other.id))
}

fn end_of_today() -> DateTime<Utc> {
    let today = chrono::Local::now().date_naive();
    start_of(today.succ_opt().unwrap_or(today))
}
