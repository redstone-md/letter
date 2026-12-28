//! Accounts that are not read: silence from them means nothing.

use chrono::TimeDelta;

use super::{
    look::Look,
    plan::{Marks, NotRead, Pace, Plan, Said, Signal, Target},
};

/// A server may be away for a while.
const PATIENCE: TimeDelta = TimeDelta::minutes(15);
/// A line that breaks again and again is told now and then.
const FLAPPING: TimeDelta = TimeDelta::hours(6);

impl Look {
    pub(super) fn plan_faults(&self, plan: &mut Plan) {
        let not_read = &self.glance.not_read;
        plan.standing.has_faults = !not_read.is_empty();
        let now = self.now();
        let read_again = self.signals.keys().filter(|name| {
            name.strip_prefix("account/")
                .is_some_and(|id| not_read.iter().all(|it| it.account.as_str() != id))
        });
        let is_old = |name: &&String| self.signals[*name] + FLAPPING <= now;
        plan.marks
            .forgotten
            .extend(read_again.filter(is_old).cloned());
        if self.glance.is_waking || self.clock().night_at(now).is_some() {
            return;
        }
        let untold: Vec<&NotRead> = not_read
            .iter()
            .filter(|it| it.needs_user || it.since.is_none_or(|since| since + PATIENCE <= now))
            .filter(|it| !self.signals.contains_key(&note(it)))
            .collect();
        if untold.is_empty() {
            return;
        }
        plan.signals.push(Signal {
            tag: "accounts".into(),
            said: Said::NotRead(untold.iter().map(|it| (*it).clone()).collect()),
            target: Target::Accounts,
            pace: Pace::Usual,
            snooze: None,
            code: None,
            marks: Marks {
                notes: untold.iter().map(|it| (note(it), now)).collect(),
                ..Marks::default()
            },
        });
    }
}

fn note(account: &NotRead) -> String {
    format!("account/{}", account.account.as_str())
}
