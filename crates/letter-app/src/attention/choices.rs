//! Until when something can wait (section 7.10): only times that make sense.

use chrono::{DateTime, Datelike, Days, Local, NaiveTime, TimeDelta, Timelike, Utc, Weekday};

use crate::{
    session::attention::PATIENCE,
    shared::calendar::{MORNING, local, working_days_after},
};

/// "Later today" is so far away, on the full hour.
const LATER: TimeDelta = TimeDelta::hours(3);
/// Nobody wants mail back after this hour.
const EVENING: u32 = 21;
const BEFORE_DATE: Days = Days::new(2);
/// Mail that comes back sooner was not put away.
const SOONEST: TimeDelta = TimeDelta::hours(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Today(DateTime<Utc>),
    Tomorrow(DateTime<Utc>),
    WorkingDays(DateTime<Utc>),
    Monday(DateTime<Utc>),
    BeforeDate(DateTime<Utc>),
    /// A time that the user types.
    Other,
}

impl Choice {
    pub fn at(self) -> Option<DateTime<Utc>> {
        match self {
            Self::Today(at)
            | Self::Tomorrow(at)
            | Self::WorkingDays(at)
            | Self::Monday(at)
            | Self::BeforeDate(at) => Some(at),
            Self::Other => None,
        }
    }
}

/// The times to choose from, in their order, and always a time of one's own. A
/// case with a date only waits until some time before it.
pub fn choices(now: DateTime<Utc>, due: Option<DateTime<Utc>>) -> Vec<Choice> {
    let here = now.with_timezone(&Local);
    let today = here.date_naive();
    let tomorrow = today + Days::new(1);
    let monday = tomorrow.week(Weekday::Mon).last_day() + Days::new(1);
    let mut choices = Vec::new();

    let evening = (here + LATER).naive_local();
    if evening.date() == today && evening.hour() < EVENING {
        let hour = NaiveTime::from_hms_opt(evening.hour(), 0, 0).unwrap_or(MORNING);
        choices.push(Choice::Today(local(today, hour)));
    }
    choices.push(Choice::Tomorrow(local(tomorrow, MORNING)));
    choices.push(Choice::WorkingDays(local(
        working_days_after(today, PATIENCE),
        MORNING,
    )));
    // On Sunday it is tomorrow.
    if today.weekday() != Weekday::Sun {
        choices.push(Choice::Monday(local(monday, MORNING)));
    }
    let before = due.and_then(|due| {
        let day = due.with_timezone(&Local).date_naive();
        Some(local(day.checked_sub_days(BEFORE_DATE)?, MORNING))
    });
    choices.extend(before.map(Choice::BeforeDate));

    choices.retain(|choice| {
        let is_early = |at| at >= now + SOONEST && due.is_none_or(|due| at < due);
        choice.at().is_some_and(is_early)
    });
    choices.sort_by_key(|choice| choice.at());
    // One time is offered once: the plainer name stands first.
    choices.dedup_by_key(|choice| choice.at());
    choices.push(Choice::Other);
    choices
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn at(day: u32, hour: u32) -> DateTime<Utc> {
        let day = NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        local(day, NaiveTime::from_hms_opt(hour, 0, 0).unwrap())
    }

    /// 28 December 2026 is a Monday.
    #[test]
    fn only_times_that_make_sense_are_offered() {
        let noon = choices(at(28, 12), None);
        assert_eq!(noon[0], Choice::Today(at(28, 15)));
        assert_eq!(noon[1], Choice::Tomorrow(at(29, 9)));
        assert_eq!(noon[2], Choice::WorkingDays(at(31, 9)));
        assert!(matches!(noon[3], Choice::Monday(_)));
        assert_eq!(noon.last(), Some(&Choice::Other));

        let late = choices(at(27, 22), None);
        assert_eq!(late[0], Choice::Tomorrow(at(28, 9)));
        assert!(!late.iter().any(|it| matches!(it, Choice::Monday(_))));
    }

    #[test]
    fn a_case_does_not_wait_beyond_its_date() {
        let soon = choices(at(28, 12), Some(at(29, 8)));
        assert_eq!(soon, [Choice::Today(at(28, 15)), Choice::Other]);
        let near = choices(at(28, 12), Some(at(30, 18)));
        assert!(
            near.iter()
                .all(|it| it.at().is_none_or(|at_| at_ < at(30, 18)))
        );
        // Two days before the date is the working day that counts anyway.
        let far = choices(at(21, 12), Some(at(28, 18)));
        assert!(far.contains(&Choice::BeforeDate(at(26, 9))));
        // Half an hour later is no waiting.
        let early = choices(at(28, 8) + TimeDelta::minutes(30), Some(at(30, 18)));
        assert_eq!(early[0], Choice::Today(at(28, 11)));
        assert_eq!(choices(at(28, 12), Some(at(27, 9))), [Choice::Other]);
    }
}
