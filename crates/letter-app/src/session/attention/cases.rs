use chrono::{DateTime, Utc};
use letter_attention::{Case, CaseState, ClosedBy, Ledger, MessageKey, Party, ReasonValue, Rule};
use letter_mail::{Exchange, MessageId};

use super::{
    super::attention_state::{CaseRow, DueTime},
    board::BoardReader,
};
use crate::{app::triage::Fault, shared::calendar::start_of};

/// Rows that are read at once.
const TOGETHER: usize = 50;

impl BoardReader {
    /// In the order of the list, and no more than `limit` when only the start
    /// of it is wanted.
    pub(super) fn open_cases(
        &self,
        now: DateTime<Utc>,
        limit: Option<usize>,
    ) -> Result<Vec<CaseRow>, Fault> {
        let tonight = end_of_today();
        let mut cases = self.work.cases(CaseState::NeedsMe, now)?;
        cases.sort_by_cached_key(|case| rank(case, now, tonight));
        let mut rows = Vec::new();
        let mut cases = cases.into_iter().peekable();
        while cases.peek().is_some() && limit.is_none_or(|limit| rows.len() < limit) {
            let some = cases.by_ref().take(TOGETHER).collect();
            let found = self.rows_of(some, now)?.into_iter();
            rows.extend(found.filter(|row| self.start.is_none_or(|start| start.keeps(row))));
        }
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
        for (key, standing) in case
            .messages
            .iter()
            .zip(self.store.standing(&case.messages)?)
        {
            if !accounts.contains(key.account()) {
                accounts.push(key.account().clone());
            }
            messages.extend(standing.copies.first());
            exchange = exchange.and(standing.exchange);
            is_unread |= standing.is_unread;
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
        if let Some(known) = self.panels.borrow().get(id) {
            return Ok(known.clone());
        }
        let organisation = self.work.organisation(id.as_str())?;
        let panel = organisation.and_then(|organisation| organisation.panel);
        self.panels.borrow_mut().insert(id.clone(), panel.clone());
        Ok(panel)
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
fn rank(
    case: &Case,
    now: DateTime<Utc>,
    tonight: DateTime<Utc>,
) -> (u8, Option<DateTime<Utc>>, DateTime<Utc>, i64) {
    let (rank, at) = match due_time(case, now) {
        DueTime::Passed(at) => (0, Some(at)),
        DueTime::At { at, .. } if at <= tonight => (1, Some(at)),
        DueTime::Today | DueTime::NotUnderstood => (2, None),
        DueTime::At { at, .. } => (3, Some(at)),
        DueTime::Awaited => (4, None),
        DueTime::None => (5, None),
    };
    (rank, at, case.opened_at, case.id.0)
}

fn end_of_today() -> DateTime<Utc> {
    let today = chrono::Local::now().date_naive();
    start_of(today.succ_opt().unwrap_or(today))
}
