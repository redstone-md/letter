//! The start date (section 18): which old mail may still need the user.

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use letter_attention::{Facts, Party, ReasonValue, Rule, StoredAnalysis, UnclearGroup, What};

use super::attention_state::{CaseRow, DueTime};
use crate::shared::calendar::start_of;

/// The moment from which mail counts. Older mail is measured against it and not
/// against the clock, so that nothing leaves the board by waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start(pub(super) DateTime<Utc>);

/// What old mail says of itself, whether it opened a case or stands on Unclear
/// because its sender is not proven.
struct Remains<'a> {
    party: &'a Party,
    at: DateTime<Utc>,
    due: Option<DateTime<Utc>>,
    /// It names a date nobody could read, or brings an awaited answer.
    is_open_end: bool,
    has_number: bool,
    is_loss: bool,
    is_unread: bool,
}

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
        let is_loss = case.consequence.is_some()
            || case.reasons.iter().any(|reason| reason.rule == Rule::Loss);
        case.is_chosen()
            || self.concerns(&Remains {
                party: &case.party,
                at: case.last_news_at,
                due: case.due.at(),
                is_open_end: matches!(case.due, DueTime::NotUnderstood | DueTime::Awaited),
                has_number: case.case_number.is_some(),
                is_loss,
                is_unread: case.is_unread,
            })
    }

    fn concerns(self, mail: &Remains) -> bool {
        let within = |days| mail.at >= self.days_before(days);
        let is_open = mail.due >= Some(self.days_before(Self::UNCLEAR));
        if is_open || mail.has_number || within(Self::UNCLEAR) {
            return true;
        }
        match mail.party {
            // One that was opened is forgotten sooner.
            Party::Organisation(_) if mail.is_loss && mail.is_unread => within(Self::LOSS),
            Party::Organisation(_) => (mail.is_loss || mail.is_open_end) && within(Self::NEW_TEXT),
            Party::Person(_) => within(Self::NEW_TEXT),
        }
    }

    pub fn unclear_from(self) -> DateTime<Utc> {
        self.days_before(Self::UNCLEAR)
    }

    /// Whether mail beyond the rows that were looked at counts on Unclear. Old
    /// losses and dates are looked at wherever they stand.
    pub fn counts_unclear(self, group: Option<&UnclearGroup>, at: DateTime<Utc>) -> bool {
        at >= self.unclear_from() || group.is_some_and(is_new_text) && at >= self.new_texts_from()
    }

    pub fn new_texts_from(self) -> DateTime<Utc> {
        self.days_before(Self::NEW_TEXT)
    }

    /// The same for mail on Unclear. A ticket whose sender is not proven stands
    /// there and nowhere else, so its date and number count as those of a case.
    pub fn keeps_unclear(
        self,
        analysis: &StoredAnalysis,
        at: DateTime<Utc>,
        is_unread: bool,
    ) -> bool {
        let group = analysis.group.as_ref();
        if self.counts_unclear(group, at) {
            return true;
        }
        if let Some(UnclearGroup::UrgentBulk | UnclearGroup::BulkMail) = group {
            return false;
        }
        let mut rules = analysis.reasons.iter().map(|reason| reason.rule);
        let is_demand =
            |rule: Rule| rule.raises() && !matches!(rule, Rule::NewText | Rule::NotReadHere);
        let facts = analysis.facts.as_ref();
        facts.is_some_and(|facts| {
            rules.clone().any(is_demand)
                && self.concerns(&Remains {
                    is_loss: rules.any(|rule| rule == Rule::Loss),
                    ..remains(facts, at, is_unread)
                })
        })
    }
}

fn is_new_text(group: &UnclearGroup) -> bool {
    matches!(
        group,
        UnclearGroup::FirstSeen(Party::Organisation(_))
            | UnclearGroup::Text(_)
            | UnclearGroup::Unnoticed
            | UnclearGroup::Doubted
    )
}

/// What the words of a mail say. A loss counts only if a rule found it.
fn remains(facts: &Facts, at: DateTime<Utc>, is_unread: bool) -> Remains<'_> {
    let counted = facts.text.findings.iter().filter(|finding| finding.counts);
    let dates = counted.clone().filter_map(|finding| match &finding.what {
        What::Deadline(deadline) => Some(deadline.at),
        _ => None,
    });
    let starts = facts
        .appointment
        .as_ref()
        .and_then(|it| it.starts.as_ref()?.at);
    Remains {
        party: &facts.sender.party,
        at,
        due: dates.clone().flatten().chain(starts).max(),
        is_open_end: dates.clone().any(|date| date.is_none()),
        has_number: counted
            .clone()
            .any(|finding| matches!(finding.what, What::CaseNumber(_))),
        is_loss: false,
        is_unread,
    }
}

impl CaseRow {
    /// The user put it here, now or by an earlier "Later".
    pub(super) fn is_chosen(&self) -> bool {
        let mut reasons = self.reasons.iter();
        self.came_back.is_some()
            || reasons.any(|reason| matches!(reason.value, ReasonValue::YouDecided { .. }))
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
