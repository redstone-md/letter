//! What stands first on Now.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::Case;

use super::{
    super::attention_state::{CaseRow, DueTime},
    cases::due_time,
};

/// Dates of so many days ahead stand above everything else.
const AHEAD: TimeDelta = TimeDelta::days(7);
/// Missed since then, a date stands among those that are still ahead.
const JUST_MISSED: TimeDelta = TimeDelta::days(1);
/// A date missed since then may still be saved.
const LATELY: TimeDelta = TimeDelta::days(14);
/// The same for everything that names no date.
const FORGOTTEN: TimeDelta = TimeDelta::days(60);
/// A loss without a date counts as today for so long.
pub(super) const TODAY: TimeDelta = TimeDelta::days(1);

/// The dates of these days, the nearest first; losses of today without a date;
/// what was missed lately; losses of earlier days; later dates; an answer that
/// was waited for; the rest, the oldest question first. Old remains come last.
pub(super) fn rank(case: &Case, now: DateTime<Utc>) -> (u8, i64, i64) {
    let soonest = |at: DateTime<Utc>| at.timestamp();
    let newest = |at: DateTime<Utc>| -at.timestamp();
    let due = due_time(case, now);
    let opened = case.opened_at;
    let (rank, order) = match due {
        DueTime::At { at, .. } if at - now <= AHEAD => (0, soonest(at)),
        DueTime::Passed(at) if now - at <= JUST_MISSED => (0, soonest(at)),
        due if is_past(due, case.last_news_at, now) => (8, newest(case.last_news_at)),
        DueTime::Today => (1, newest(case.last_news_at)),
        DueTime::Passed(at) => (2, newest(at)),
        DueTime::Said(at) => (3, newest(at)),
        DueTime::NotUnderstood => (4, soonest(opened)),
        DueTime::At { at, .. } => (5, soonest(at)),
        DueTime::Awaited => (6, soonest(opened)),
        DueTime::None => (7, soonest(opened)),
    };
    (rank, order, case.id.0)
}

fn is_past(due: DueTime, last_news_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    match due {
        DueTime::At { .. } | DueTime::Today => false,
        // News after the date means that it goes on.
        DueTime::Passed(at) => now - at.max(last_news_at) > LATELY,
        DueTime::Said(at) => now - at > LATELY,
        _ => now - last_news_at > FORGOTTEN,
    }
}

impl CaseRow {
    /// Whether it is an old remain that Now folds away. Nothing that the user
    /// put there himself is.
    pub(super) fn is_past(&self, now: DateTime<Utc>) -> bool {
        !self.is_chosen() && is_past(self.due, self.last_news_at, now)
    }
}
