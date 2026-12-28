//! The start date (section 18): which old mail may still need the user, and how
//! much there is of the rest.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use letter_attention::{MessageKey, Party, ReasonValue, Rule, UnclearGroup};

use super::{
    attention::BoardReader,
    attention_state::{Board, CaseRow, DueTime, Unclear, UnreadPile},
};
use crate::{
    app::triage::{Fault, MailboxNotes},
    shared::calendar::start_of,
};

/// The moment from which mail counts. Older mail is measured against it and not
/// against the clock, so that nothing leaves the board by waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start(pub(super) DateTime<Utc>);

impl Start {
    /// Older mail that would be unclear is worth a look for so long.
    const UNCLEAR: i64 = 14;
    /// The same for new texts of an organisation, which may be tickets in words
    /// that Letter does not know, and for questions.
    const NEW_TEXT: i64 = 30;
    /// For threats of a loss.
    const LOSS: i64 = 60;

    pub fn on(day: NaiveDate) -> Self {
        Self(start_of(day))
    }

    fn days_before(self, days: i64) -> DateTime<Utc> {
        self.0 - TimeDelta::days(days)
    }

    /// Whether a case from before the start may still need the user.
    pub fn keeps(self, case: &CaseRow) -> bool {
        let within = |days| case.last_news_at >= self.days_before(days);
        let says = |value: fn(&ReasonValue) -> bool| {
            case.reasons.iter().any(|reason| value(&reason.value))
        };
        let is_chosen =
            case.came_back.is_some() || says(|it| matches!(it, ReasonValue::YouDecided { .. }));
        let is_open = match case.due {
            DueTime::At { .. } => true,
            DueTime::Passed(at) => at >= self.days_before(Self::UNCLEAR),
            _ => false,
        };
        if is_chosen || is_open || case.case_number.is_some() || within(Self::UNCLEAR) {
            return true;
        }
        let is_loss = case.consequence.is_some()
            || case.reasons.iter().any(|reason| reason.rule == Rule::Loss);
        match case.party {
            // One that was opened is forgotten sooner.
            Party::Organisation(_) if is_loss && case.is_unread => within(Self::LOSS),
            Party::Organisation(_) => is_loss && within(Self::NEW_TEXT),
            Party::Person(_) => within(Self::NEW_TEXT),
        }
    }

    /// Whether mail of this moment can be on Unclear at all.
    pub fn reaches(self, at: DateTime<Utc>) -> bool {
        at >= self.days_before(Self::NEW_TEXT)
    }

    pub fn unclear_from(self) -> DateTime<Utc> {
        self.days_before(Self::UNCLEAR)
    }

    pub fn keeps_unclear(self, group: Option<&UnclearGroup>, at: DateTime<Utc>) -> bool {
        let is_new_text = matches!(
            group,
            Some(UnclearGroup::FirstSeen(Party::Organisation(_)) | UnclearGroup::Text(_))
        );
        at >= self.unclear_from() || is_new_text && self.reaches(at)
    }
}

impl BoardReader {
    pub(super) fn unread(&self, cases: &[CaseRow], unclear: &Unclear) -> Result<UnreadPile, Fault> {
        let mut pile = UnreadPile {
            total: self.store.unread_before(DateTime::<Utc>::MAX_UTC)?,
            older: HashMap::new(),
        };
        let Some(Start(start)) = self.start else {
            return Ok(pile);
        };
        pile.older = self.store.unread_before(start)?;
        for key in standing(cases, unclear) {
            if self.store.unread_since(key)?.is_some_and(|at| at < start)
                && let Some(count) = pile.older.get_mut(key.account())
            {
                *count = count.saturating_sub(1);
            }
        }
        Ok(pile)
    }

    /// The month up to which the first look can speak for the mail.
    pub(super) fn read_back_to(&self) -> Result<Option<DateTime<Utc>>, Fault> {
        let mut newest = None;
        let notes = MailboxNotes::new(self.store.clone(), self.work.clone());
        let folders = self.store.folders(None)?;
        let accounts: HashSet<_> = folders.into_iter().map(|folder| folder.account).collect();
        for account in accounts {
            let Some(date) = notes.read_back_to(&account)? else {
                return Ok(None);
            };
            newest = newest.max(Some(date));
        }
        Ok(newest.filter(|date| *date > DateTime::UNIX_EPOCH))
    }
}

/// Every mail that has a line on the board.
fn standing<'a>(
    cases: &'a [CaseRow],
    unclear: &'a Unclear,
) -> impl Iterator<Item = &'a MessageKey> {
    let rows = unclear.entries.iter().flat_map(|entry| &entry.rows);
    let cases = cases.iter().flat_map(|case| &case.keys);
    cases
        .chain(rows.map(|row| &row.key))
        .collect::<HashSet<_>>()
        .into_iter()
}

impl Board {
    pub fn standing_keys(&self) -> HashSet<MessageKey> {
        standing(&self.needs_me, &self.unclear).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use letter_attention::Reason;

    use super::*;

    const START: NaiveDate = NaiveDate::from_ymd_opt(2026, 12, 28).expect("a day");

    fn ago(days: i64) -> DateTime<Utc> {
        start_of(START) - TimeDelta::days(days)
    }

    fn old(days: i64) -> CaseRow {
        CaseRow {
            last_news_at: ago(days),
            ..CaseRow::sample(1)
        }
    }

    #[test]
    fn old_cases_stay_while_they_may_need_the_user() {
        let start = Start::on(START);
        let person = || Party::Person("eva@person.example".into());
        let loss = |days, is_unread| CaseRow {
            reasons: vec![Reason {
                rule: Rule::Loss,
                value: ReasonValue::Quote("the server will be removed".into()),
                source: None,
            }],
            is_unread,
            ..old(days)
        };
        let cases = [
            ("recent", old(13), true),
            ("a month old", old(30), false),
            (
                "due ahead",
                CaseRow {
                    due: DueTime::At {
                        at: ago(-3),
                        is_uncertain: false,
                    },
                    ..old(200)
                },
                true,
            ),
            (
                "just missed",
                CaseRow {
                    due: DueTime::Passed(ago(13)),
                    ..old(200)
                },
                true,
            ),
            (
                "long missed",
                CaseRow {
                    due: DueTime::Passed(ago(15)),
                    ..old(200)
                },
                false,
            ),
            (
                "a ticket",
                CaseRow {
                    case_number: Some("417".into()),
                    ..old(900)
                },
                true,
            ),
            (
                "a person",
                CaseRow {
                    party: person(),
                    ..old(29)
                },
                true,
            ),
            (
                "a person long ago",
                CaseRow {
                    party: person(),
                    ..old(31)
                },
                false,
            ),
            ("a loss nobody opened", loss(59, true), true),
            ("a loss that was read", loss(31, false), false),
        ];
        for (name, case, is_kept) in cases {
            assert_eq!(start.keeps(&case), is_kept, "{name}");
        }
    }
}
