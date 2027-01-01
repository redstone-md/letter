use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Case, CaseState, ClosedBy, Ledger, MessageKey, Party, ReasonValue, Rule};
use letter_mail::{Exchange, MessageId};

use super::{
    super::attention_state::{CaseRow, DueTime},
    board::BoardReader,
    ranking::{TODAY, rank},
};
use crate::app::triage::Fault;

/// Rows that are read at once.
const TOGETHER: usize = 50;

impl BoardReader {
    /// In the order of the list, old remains at its end, and no more than
    /// `limit` when only the start of it is wanted.
    pub(super) fn open_cases(
        &self,
        now: DateTime<Utc>,
        limit: Option<usize>,
    ) -> Result<Vec<CaseRow>, Fault> {
        let mut cases = self.work.cases(CaseState::NeedsMe, now)?;
        cases.sort_by_cached_key(|case| rank(case, now));
        let mut rows = Vec::new();
        let mut cases = cases.into_iter().peekable();
        while cases.peek().is_some() && limit.is_none_or(|limit| rows.len() < limit) {
            let some = cases.by_ref().take(TOGETHER).collect();
            let found = self.rows_of(some, now)?.into_iter();
            rows.extend(found.filter(|row| self.start.is_none_or(|start| start.keeps(row))));
        }
        for row in &mut rows {
            row.is_old = row.is_past(now);
        }
        // The user put some of them there himself.
        rows.sort_by_key(|row| row.is_old);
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
            is_old: false,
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
        // Letter opens the case of a trouble without an end long after its
        // mail, so that mail is no news of today.
        let late = content
            .reasons
            .iter()
            .find_map(|reason| match reason.value {
                ReasonValue::OpenFor { minutes, .. } => TimeDelta::try_minutes(minutes.into()),
                _ => None,
            });
        let said_at = case.last_news_at - late.unwrap_or_default();
        if now - said_at <= TODAY {
            DueTime::Today
        } else {
            DueTime::Said(said_at)
        }
    } else if is_awaited {
        DueTime::Awaited
    } else {
        DueTime::None
    }
}

#[cfg(test)]
mod tests {
    use letter_attention::{
        AccountId, AnswerWay, CaseDraft, CaseId, OrganisationId, Quote, Reason,
    };
    use letter_core::{SourceRange, TextPart};

    use super::*;

    /// Opened today, but the mail that told of it is weeks old.
    #[test]
    fn a_trouble_told_late_is_not_from_today() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).expect("a date");
        let source = SourceRange {
            part: TextPart::Subject,
            start: 0,
            end: 4,
        };
        let open_for = |minutes| Case {
            id: CaseId(1),
            content: CaseDraft {
                party: Party::Organisation(OrganisationId::new("host.example")),
                who: "Host Nord".into(),
                title: "Line down".into(),
                account: AccountId::from_address("ops@example.com"),
                due: None,
                has_countdown: false,
                consequence: Some(Quote {
                    text: "Line".into(),
                    source,
                }),
                answer_way: AnswerWay::Panel,
                case_number: None,
                matter: None,
                objects: Vec::new(),
                reasons: vec![Reason {
                    rule: Rule::BrokenPattern,
                    value: ReasonValue::OpenFor {
                        minutes,
                        usual: None,
                    },
                    source: None,
                }],
                invitation: None,
            },
            state: CaseState::NeedsMe,
            opened_at: now,
            closed: None,
            is_said_closed: false,
            messages: Vec::new(),
            last_news_at: now,
        };
        assert_eq!(due_time(&open_for(61), now), DueTime::Today);
        let long_ago = now - TimeDelta::days(27);
        let said = due_time(&open_for(27 * 24 * 60), now);
        assert_eq!(said, DueTime::Said(long_ago));
    }
}
