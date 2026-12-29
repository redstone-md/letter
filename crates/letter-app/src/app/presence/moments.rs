//! When a case is told again, seen from the moment Letter first knew its date.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Case, DeadlineBasis, PortError, SignalLog as _};
use letter_settings::NotificationSettings;
use letter_work::WorkStore;

use super::{alerts::is_loss, clock::DayClock, look::case_tag};
use crate::shared::zone::local_zone;

/// Letter's own reminder of a loss without a date.
const UNDATED: TimeDelta = TimeDelta::hours(4);
/// "In 1 hour" is the only note about a moment that comes, and clocks differ a
/// little.
const LONGEST_NOTE: TimeDelta = TimeDelta::hours(2);
const BEFORE_INVITATION: TimeDelta = TimeDelta::minutes(15);

/// One moment at which a case is told again.
pub(super) struct Moment {
    name: &'static str,
    pub at: DateTime<Utc>,
}

impl Moment {
    /// Written down once it was told.
    pub fn note(&self, prefix: &str) -> String {
        format!("{prefix}/{}", self.name)
    }
}

/// Every reminder of an open case, told or not, for its card.
pub fn reminders_of(
    case: &Case,
    settings: &NotificationSettings,
    work: &WorkStore,
) -> Result<Vec<DateTime<Utc>>, PortError> {
    if due_of(case).is_none() && !is_loss(case) {
        return Ok(Vec::new());
    }
    let now = Utc::now();
    let seen = notes(work, now)?.get(&seen_note(&notes_of(case))).copied();
    let clock = DayClock {
        zone: local_zone(),
        settings,
    };
    // Before the first look there is no note yet; it comes within a second.
    let moments = moments(&clock, case, seen.unwrap_or(case.opened_at));
    Ok(moments.into_iter().map(|moment| moment.at).collect())
}

/// At half and at 85 % of the time left.
pub(super) fn moments(clock: &DayClock, case: &Case, seen: DateTime<Utc>) -> Vec<Moment> {
    let moment = |name, at, limit| Moment {
        name,
        at: outside_quiet_hours(clock, at, seen, limit),
    };
    let Some(due) = due_of(case) else {
        return vec![moment("own", seen + UNDATED, None)];
    };
    if due <= seen {
        return Vec::new();
    }
    if case.content.invitation.is_some() {
        return vec![moment("start", due - BEFORE_INVITATION, Some(due))];
    }
    let basis = case.content.due.as_ref().map(|due| due.basis);
    let is_whole_day = basis == Some(DeadlineBasis::By);
    let aim = Some(clock.end_of_work(clock.day(due)))
        .filter(|end| is_whole_day && *end > seen && *end < due)
        .unwrap_or(due);
    let left = aim - seen;
    let late = moment("late", seen + left / 20 * 17, Some(due));
    let half = moment("half", seen + left / 2, Some(due));
    if half.at != late.at {
        return vec![half, late];
    }
    // One night moved both to one moment, where the second says nothing. The
    // first keeps its distance when there is room for it.
    let half = moment("half", seen + (late.at - seen) / 2, Some(due));
    if half.at < late.at {
        vec![half, late]
    } else {
        vec![late]
    }
}

/// Nobody hears a reminder at night, so it comes before the quiet hours, or
/// after them when the case was not known yet.
fn outside_quiet_hours(
    clock: &DayClock,
    at: DateTime<Utc>,
    seen: DateTime<Utc>,
    limit: Option<DateTime<Utc>>,
) -> DateTime<Utc> {
    let Some(night) = clock.night_at(at) else {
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

fn due_of(case: &Case) -> Option<DateTime<Utc>> {
    case.content.due.as_ref()?.at
}

/// What was told and when. A clock that was far ahead for a while leaves notes
/// from the future; they would keep every reminder silent until then.
pub(super) fn notes(
    work: &WorkStore,
    now: DateTime<Utc>,
) -> Result<HashMap<String, DateTime<Utc>>, PortError> {
    let mut notes = work.signals()?;
    notes.retain(|_, at| *at <= now + LONGEST_NOTE);
    Ok(notes)
}

/// Another date of the same case has its own reminders.
pub(super) fn notes_of(case: &Case) -> String {
    let date = due_of(case).map_or_else(|| "undated".to_owned(), |at| at.timestamp().to_string());
    format!("{}/{date}", case_tag(case.id))
}

/// Since when Letter knows the date.
pub(super) fn seen_note(prefix: &str) -> String {
    format!("{prefix}/seen")
}
