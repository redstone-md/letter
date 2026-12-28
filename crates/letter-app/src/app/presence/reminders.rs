//! Reminders of cases that wait: at half and at 85 % of the time left.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Case, DeadlineBasis};

use super::{
    alerts::is_loss,
    look::{Look, case_tag},
    plan::{Occasion, Pace, Plan, Signal},
};

/// Letter's own reminder of a loss without a date.
const UNDATED: TimeDelta = TimeDelta::hours(4);
const BEFORE_INVITATION: TimeDelta = TimeDelta::minutes(15);
/// A date that passed longer ago is only seen on Now.
const LATE: TimeDelta = TimeDelta::hours(24);

/// One moment at which a case is told again.
struct Moment {
    note: String,
    at: DateTime<Utc>,
}

impl Look {
    pub(super) fn plan_reminders(&self, plan: &mut Plan) {
        self.forget_settled(plan);
        plan.standing.cases = self.cases.iter().map(|case| case.id).collect();
        let now = self.now();
        let night = self.clock().night_at(now);
        for case in &self.cases {
            let due = case.content.due.as_ref().and_then(|due| due.at);
            if due.is_none() && !is_loss(case) {
                continue;
            }
            let prefix = notes_of(case, due);
            // The time left is counted from the first look at this date, so a
            // corrected date begins anew.
            let seen = format!("{prefix}/seen");
            let Some(seen) = self.signals.get(&seen).copied() else {
                plan.marks.notes.push((seen, now));
                continue;
            };
            let mut ripe = self.moments(case, due, seen, &prefix);
            ripe.retain(|moment| moment.at <= now && !self.signals.contains_key(&moment.note));
            if ripe.is_empty() || self.glance.is_waking {
                continue;
            }
            let mut notes: Vec<_> = ripe.into_iter().map(|moment| (moment.note, now)).collect();
            if let Some(signal) = self.signal_of(case, plan) {
                signal.marks.notes.append(&mut notes);
                continue;
            }
            if self.is_told_later(case) {
                continue;
            }
            if let Some(night) = night
                && (!self.ends_in(case, night) || self.has_rung(case, night))
            {
                continue;
            }
            if due.is_some_and(|at| at + LATE < now) {
                plan.marks.notes.append(&mut notes);
                continue;
            }
            if night.is_some() {
                notes.push((super::alerts::night_note(case), now));
            }
            let occasion = match due {
                Some(_) => Occasion::Reminder,
                None => Occasion::OwnReminder,
            };
            let mut signal = self.tell_case(case, occasion, Pace::Usual);
            signal.marks.notes = notes;
            plan.signals.push(signal);
        }
    }

    /// The case is spoken of at this moment, which reminds of it as well.
    fn signal_of<'a>(&self, case: &Case, plan: &'a mut Plan) -> Option<&'a mut Signal> {
        let alerts = self.due.iter().chain(&self.unanswered);
        let alerts: Vec<_> = alerts
            .filter(|alert| alert.request.case == Some(case.id))
            .map(|alert| alert.id)
            .collect();
        let tag = case_tag(case.id);
        plan.signals.iter_mut().find(|signal| {
            signal.tag == tag || signal.marks.alerts.iter().any(|id| alerts.contains(id))
        })
    }

    /// An alert of the case is on its way, or the user asked for an hour.
    fn is_told_later(&self, case: &Case) -> bool {
        let is_coming = |signal: &letter_attention::Alert| {
            signal.request.case == Some(case.id)
                && self.sort_of(signal) != letter_attention::AlertSort::Digest
        };
        self.snoozed_until(&case_tag(case.id)).is_some() || self.due.iter().any(is_coming)
    }

    fn moments(
        &self,
        case: &Case,
        due: Option<DateTime<Utc>>,
        seen: DateTime<Utc>,
        prefix: &str,
    ) -> Vec<Moment> {
        let moment = |name: &str, at, limit| Moment {
            note: format!("{prefix}/{name}"),
            at: self.outside_quiet_hours(at, seen, limit),
        };
        let Some(due) = due else {
            return vec![moment("own", seen + UNDATED, None)];
        };
        if due <= seen {
            return Vec::new();
        }
        if case.content.invitation.is_some() {
            return vec![moment("start", due - BEFORE_INVITATION, Some(due))];
        }
        let is_whole_day = case
            .content
            .due
            .as_ref()
            .is_some_and(|due| due.basis == DeadlineBasis::By);
        let clock = self.clock();
        let aim = Some(clock.end_of_work(clock.day(due)))
            .filter(|end| is_whole_day && *end > seen && *end < due)
            .unwrap_or(due);
        let left = aim - seen;
        vec![
            moment("half", seen + left / 2, Some(due)),
            moment("late", seen + left / 20 * 17, Some(due)),
        ]
    }

    /// Nobody hears a reminder at night, so it comes before the quiet hours,
    /// or after them when the case was not known yet.
    fn outside_quiet_hours(
        &self,
        at: DateTime<Utc>,
        seen: DateTime<Utc>,
        limit: Option<DateTime<Utc>>,
    ) -> DateTime<Utc> {
        let Some(night) = self.clock().night_at(at) else {
            return at;
        };
        if night.from > seen {
            night.from - TimeDelta::minutes(1)
        } else if limit.is_none_or(|limit| night.to < limit) {
            night.to
        } else {
            at
        }
    }

    /// Notes of cases that are closed or put away.
    fn forget_settled(&self, plan: &mut Plan) {
        let open: Vec<_> = self
            .cases
            .iter()
            .map(|case| format!("{}/", case_tag(case.id)))
            .collect();
        let settled = self.signals.keys().filter(|name| {
            name.starts_with("case/") && !open.iter().any(|case| name.starts_with(case.as_str()))
        });
        plan.marks.forgotten.extend(settled.cloned());
    }
}

fn notes_of(case: &Case, due: Option<DateTime<Utc>>) -> String {
    let date = due.map_or_else(|| "undated".to_owned(), |at| at.timestamp().to_string());
    format!("{}/{date}", case_tag(case.id))
}
