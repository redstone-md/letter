//! Days and hours as they are where the user lives.

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};

/// When a day of work begins, unless somebody says otherwise.
pub const MORNING: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).expect("a time of the day");

pub fn start_of(day: NaiveDate) -> DateTime<Utc> {
    local(day, NaiveTime::MIN)
}

/// Some hours do not exist, where clocks change then; an hour later does.
pub fn local(day: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    let moment = day.and_time(time);
    let local = Local.from_local_datetime(&moment).earliest();
    let later = || {
        let next = moment.checked_add_signed(TimeDelta::hours(1))?;
        Local.from_local_datetime(&next).earliest()
    };
    local
        .or_else(later)
        .map_or_else(|| moment.and_utc(), |date| date.to_utc())
}

/// The morning after so many working days from today.
pub fn in_working_days(count: u32) -> DateTime<Utc> {
    local(
        working_days_after(Local::now().date_naive(), count),
        MORNING,
    )
}

pub fn working_days_before(day: NaiveDate, count: u32) -> NaiveDate {
    working_days(day, count, NaiveDate::checked_sub_days)
}

pub fn working_days_after(day: NaiveDate, count: u32) -> NaiveDate {
    working_days(day, count, NaiveDate::checked_add_days)
}

fn working_days(
    mut day: NaiveDate,
    count: u32,
    step: fn(NaiveDate, Days) -> Option<NaiveDate>,
) -> NaiveDate {
    let mut left = count;
    while left > 0 {
        let Some(next) = step(day, Days::new(1)) else {
            return day;
        };
        day = next;
        if day.weekday().number_from_monday() <= 5 {
            left -= 1;
        }
    }
    day
}
