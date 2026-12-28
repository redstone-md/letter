//! Reminders of cases that wait: at half and at 85 % of the time left.

use chrono::TimeDelta;
use letter_attention::Case;

use super::{
    alerts::is_loss,
    look::{Look, case_tag},
    moments::{moments, notes_of, seen_note},
    plan::{Occasion, Pace, Plan, Signal},
};

/// A date that passed longer ago is only seen on Now.
const LATE: TimeDelta = TimeDelta::hours(24);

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
            let prefix = notes_of(case);
            // The time left is counted from the first look at this date, so a
            // corrected date begins anew.
            let seen = seen_note(&prefix);
            let Some(seen) = self.signals.get(&seen).copied() else {
                plan.marks.notes.push((seen, now));
                continue;
            };
            let mut ripe = moments(&self.clock(), case, seen);
            ripe.retain(|moment| {
                moment.at <= now && !self.signals.contains_key(&moment.note(&prefix))
            });
            if ripe.is_empty() || self.glance.is_waking {
                continue;
            }
            let notes = ripe.iter().map(|moment| (moment.note(&prefix), now));
            let mut notes: Vec<_> = notes.collect();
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
