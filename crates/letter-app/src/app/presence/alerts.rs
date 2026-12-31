//! Which alerts are told now, one by one or together (section 12).

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Alert, AlertCause, AlertSort, Case, DeadlineBasis, Party, Rule};

use super::{
    clock::Night,
    look::{Look, alert_tag, case_tag},
    plan::{Ending, Occasion, Pace, Plan},
    telling::by_case,
};
use crate::app::triage::UNSETTLED;

/// Between two notifications that tell of many alerts.
const COLLECTED: TimeDelta = TimeDelta::minutes(10);
/// Alerts that are not urgent wait this long for others. The clock is looked at
/// every 30 seconds, and nobody shall wait for more than ten minutes.
const RIPE: TimeDelta = TimeDelta::seconds(9 * 60 + 30);
/// An alert that nobody answered is told once more.
const REPEATED: TimeDelta = TimeDelta::minutes(10);
/// Alerts at once within an hour; more are told together.
const MOST: usize = 5;
/// While a mailbox is read for the first time, only what ends within this time
/// is told. The rest is one notification when the reading is over.
const PRESSING: TimeDelta = TimeDelta::hours(6);
/// What ends so soon after the quiet hours cannot wait for them.
const MORNING: TimeDelta = TimeDelta::hours(1);

impl Look {
    pub(super) fn plan_alerts(&self, plan: &mut Plan) {
        let due = self.settle(&self.due, Ending::Dropped, plan);
        let shown = self.settle(&self.unanswered, Ending::Opened, plan);
        plan.standing.alerts = shown.iter().map(|alert| alert.id).collect();
        plan.read = [&due, &shown]
            .into_iter()
            .flatten()
            .filter(|alert| self.is_read(alert))
            .map(|alert| alert.id)
            .collect();
        plan.unanswered = shown
            .iter()
            .filter(|alert| {
                alert.request.case.is_none() && self.is_urgent(alert) && !self.is_gone(alert)
            })
            .count();
        if self.glance.is_waking {
            return;
        }
        let due: Vec<_> = due
            .into_iter()
            .filter(|alert| self.sort_of(alert) != AlertSort::Digest)
            .collect();
        if let Some(night) = self.clock().night_at(self.now()) {
            self.plan_night(&due, night, plan);
        } else {
            self.plan_day(due, plan);
            self.plan_repeats(&shown, plan);
        }
        self.plan_snoozed(&shown, plan);
    }

    /// Ends what the user has seen or settled and returns the rest.
    fn settle<'a>(&self, alerts: &'a [Alert], ending: Ending, plan: &mut Plan) -> Vec<&'a Alert> {
        let mut open = Vec::new();
        for alert in alerts {
            if self.is_attended(alert) {
                plan.ended.push((alert.id, Ending::Opened));
            } else if self.is_open(alert) {
                open.push(alert);
            } else {
                plan.ended.push((alert.id, ending));
            }
        }
        open
    }

    fn is_read(&self, alert: &Alert) -> bool {
        let letter = self.letters.get(&alert.request.message);
        letter.is_some_and(|letter| letter.is_read)
    }

    fn is_urgent(&self, alert: &Alert) -> bool {
        self.sort_of(alert) == AlertSort::AtOnce && alert.request.cause != AlertCause::Code
    }

    /// One alert for each case that cannot wait until the morning.
    fn plan_night(&self, due: &[&Alert], night: Night, plan: &mut Plan) {
        for group in by_case(due) {
            let Some(case) = group[0].request.case.and_then(|id| self.case(id)) else {
                continue;
            };
            let may_wake = group.iter().any(|alert| self.may_wake(alert, case));
            if !(may_wake || self.ends_in(case, night)) || self.has_rung(case, night) {
                continue;
            }
            let mut signal = self.tell(&group, Pace::AtOnce);
            signal.marks.notes.push((night_note(case), self.now()));
            plan.signals.push(signal);
        }
    }

    pub(super) fn ends_in(&self, case: &Case, night: Night) -> bool {
        let due = case.content.due.as_ref().and_then(|due| due.at);
        due.is_some_and(|at| at > self.now() && at <= night.to + MORNING)
    }

    pub(super) fn has_rung(&self, case: &Case, night: Night) -> bool {
        let rung = self.signals.get(&night_note(case));
        rung.is_some_and(|at| *at >= night.from)
    }

    /// A loss that happens at once or has no date, from a proven sender whom
    /// the user allowed it. Only such a case alerts at once.
    fn may_wake(&self, alert: &Alert, case: &Case) -> bool {
        let Party::Organisation(id) = &case.content.party else {
            return false;
        };
        let has_date = case
            .content
            .due
            .as_ref()
            .is_some_and(|due| due.at.is_some() && due.basis != DeadlineBasis::AtOnce);
        alert.request.sort == AlertSort::AtOnce
            && alert.request.cause == AlertCause::Case
            && !has_date
            && is_loss(case)
            && self.may_wake.contains(id)
    }

    fn plan_day(&self, due: Vec<&Alert>, plan: &mut Plan) {
        let now = self.now();
        let (codes, due): (Vec<_>, Vec<_>) = due
            .into_iter()
            .partition(|alert| alert.request.cause == AlertCause::Code);
        plan.signals
            .extend(codes.iter().map(|code| self.tell(&[code], Pace::Usual)));

        // What came while Letter was closed, asleep or quiet is told at once,
        // together and with its true age.
        let morning = self.clock().last_morning(now).unwrap_or_default();
        let fresh_since = self.glance.resumed_at.max(morning);
        let (held, fresh): (Vec<_>, Vec<_>) = due
            .into_iter()
            .partition(|alert| self.since(alert) < fresh_since);
        let is_first_reading = self.signals.contains_key(UNSETTLED);
        let held: Vec<_> = held
            .into_iter()
            .filter(|alert| !is_first_reading || self.ends_soon(alert))
            .collect();
        self.plan_held(&held, plan);

        let (urgent, collected): (Vec<_>, Vec<_>) =
            fresh.into_iter().partition(|alert| self.is_urgent(alert));
        self.plan_urgent(&urgent, plan);
        if collected.iter().any(|alert| self.is_ripe(alert)) {
            plan.signals.push(self.tell(&collected, Pace::Usual));
        }
    }

    /// After a long absence mail drips in for minutes; that must not ring for
    /// each of them.
    fn plan_held(&self, held: &[&Alert], plan: &mut Plan) {
        let pace = if !held.iter().any(|alert| self.is_urgent(alert)) {
            Pace::Usual
        } else if self.recent.len() < MOST {
            Pace::AtOnce
        } else {
            Pace::Bundle
        };
        let is_time = match pace {
            Pace::AtOnce => true,
            Pace::Bundle => self.may_bundle(),
            _ => held.iter().any(|alert| self.is_ripe(alert)),
        };
        if is_time {
            plan.signals.push(self.tell_with_age(held, pace));
        }
    }

    fn ends_soon(&self, alert: &Alert) -> bool {
        let case = alert.request.case.and_then(|id| self.case(id));
        let due = case.and_then(|case| case.content.due.as_ref()?.at);
        due.is_some_and(|at| at > self.now() && at <= self.now() + PRESSING)
    }

    fn is_ripe(&self, alert: &Alert) -> bool {
        alert.requested_at + RIPE <= self.now()
    }

    fn may_bundle(&self) -> bool {
        let last = self.last_bundle;
        last.is_none_or(|at| at + COLLECTED <= self.now())
    }

    fn plan_urgent(&self, urgent: &[&Alert], plan: &mut Plan) {
        let groups = by_case(urgent);
        if groups.is_empty() {
            return;
        }
        if self.recent.len() + groups.len() <= MOST {
            let signals = groups.iter().map(|group| self.tell(group, Pace::AtOnce));
            plan.signals.extend(signals);
        } else if self.may_bundle() {
            plan.signals.push(self.tell(urgent, Pace::Bundle));
        }
    }

    fn plan_repeats(&self, shown: &[&Alert], plan: &mut Plan) {
        let again: Vec<_> = shown
            .iter()
            .copied()
            .filter(|alert| {
                let is_old = |at: DateTime<Utc>| at + REPEATED <= self.now();
                self.is_urgent(alert)
                    && alert.repeated_at.is_none()
                    && !self.is_gone(alert)
                    && alert.posted_at.is_some_and(is_old)
                    && self.snoozed_until(&alert_tag(alert)).is_none()
            })
            .collect();
        if !again.is_empty() {
            plan.signals.push(self.tell(&again, Pace::Usual));
        }
    }

    /// "In 1 hour" is over. At night only what is over in the morning rings: the
    /// user has asked for just this moment.
    fn plan_snoozed(&self, shown: &[&Alert], plan: &mut Plan) {
        let night = self.clock().night_at(self.now());
        for (name, until) in &self.signals {
            let Some(subject) = name.strip_prefix("snooze/") else {
                continue;
            };
            let alerts: Vec<_> = shown
                .iter()
                .copied()
                .filter(|alert| alert_tag(alert) == subject)
                .collect();
            let case = self.cases.iter().find(|case| case_tag(case.id) == subject);
            if alerts.is_empty() && case.is_none() {
                plan.marks.forgotten.push(name.clone());
            } else if *until <= self.now()
                && night.is_none_or(|night| case.is_some_and(|case| self.ends_in(case, night)))
            {
                let mut signal = match case {
                    Some(case) => self.tell_case(case, Occasion::News, Pace::Usual),
                    None => self.tell(&alerts, Pace::Usual),
                };
                signal.marks.alerts = alerts.iter().map(|alert| alert.id).collect();
                signal.marks.forgotten.push(name.clone());
                plan.signals.push(signal);
            }
        }
    }
}

pub(super) fn is_loss(case: &Case) -> bool {
    let mut reasons = case.content.reasons.iter();
    case.content.consequence.is_some() || reasons.any(|reason| reason.rule == Rule::Loss)
}

pub(super) fn night_note(case: &Case) -> String {
    format!("{}/night", case_tag(case.id))
}
