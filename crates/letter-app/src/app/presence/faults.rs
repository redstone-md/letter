//! Accounts that are not read: silence from them means nothing.

use chrono::TimeDelta;

use super::{
    look::Look,
    plan::{Marks, NotRead, Pace, Plan, Said, Signal, Target},
};

/// A server may be away for a while.
const PATIENCE: TimeDelta = TimeDelta::minutes(15);
/// Mailboxes that are refused in the same look are told together.
const TOGETHER: TimeDelta = TimeDelta::seconds(20);
/// A line that breaks again and again is told now and then.
const FLAPPING: TimeDelta = TimeDelta::hours(6);

impl Look {
    pub(super) fn plan_faults(&self, plan: &mut Plan) {
        let not_read = &self.glance.not_read;
        plan.standing.has_faults = !not_read.is_empty();
        let now = self.now();
        let read_again = self.signals.keys().filter(|name| {
            let is_note = name.starts_with(BROKEN) || name.starts_with(REFUSED);
            is_note && not_read.iter().all(|it| note(it) != **name)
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
            .filter(|it| !it.is_disk_full)
            .filter(|it| it.needs_user || it.since.is_none_or(|since| since + PATIENCE <= now))
            .filter(|it| self.is_untold(it))
            .collect();
        let is_fresh = |it: &&NotRead| it.since.is_some_and(|since| now < since + TOGETHER);
        if untold.is_empty() || untold.iter().any(is_fresh) {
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

    fn is_untold(&self, account: &NotRead) -> bool {
        let Some(told) = self.signals.get(&note(account)) else {
            return true;
        };
        // It worked in between and broke again.
        let is_new = account.since.is_some_and(|since| since > *told);
        is_new && *told + FLAPPING <= self.now()
    }
}

const BROKEN: &str = "account/";
const REFUSED: &str = "refused/";

/// A refused password is another matter than a line that is down.
fn note(account: &NotRead) -> String {
    let kind = if account.needs_user { REFUSED } else { BROKEN };
    format!("{kind}{}", account.account.as_str())
}
