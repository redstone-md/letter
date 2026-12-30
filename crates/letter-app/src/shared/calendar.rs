//! Days and hours as they are where the user lives.

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

use super::zone::local_zone;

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
    morning_after(Utc::now(), count)
}

/// The same from another moment.
pub fn morning_after(from: DateTime<Utc>, count: u32) -> DateTime<Utc> {
    let day = from.with_timezone(&Local).date_naive();
    local(working_days_after(day, count), MORNING)
}

pub fn working_days_before(day: NaiveDate, count: u32) -> NaiveDate {
    let is_russia = is_russian(local_zone());
    working_days(day, count, is_russia, NaiveDate::checked_sub_days)
}

pub fn working_days_after(day: NaiveDate, count: u32) -> NaiveDate {
    let is_russia = is_russian(local_zone());
    working_days(day, count, is_russia, NaiveDate::checked_add_days)
}

/// Whether offices are closed on a day that is no weekend. The clock says where
/// the user lives, the language does not; days that move from year to year are
/// left out.
fn is_holiday(day: NaiveDate, is_russia: bool) -> bool {
    let date = (day.month(), day.day());
    if is_russia {
        matches!(
            date,
            (1, 1..=8) | (2, 23) | (3, 8) | (5, 1 | 9) | (6, 12) | (11, 4)
        )
    } else {
        matches!(date, (1, 1) | (12, 25 | 26))
    }
}

fn is_russian(zone: Tz) -> bool {
    use Tz::{
        Asia__Anadyr, Asia__Barnaul, Asia__Chita, Asia__Irkutsk, Asia__Kamchatka, Asia__Khandyga,
        Asia__Krasnoyarsk, Asia__Magadan, Asia__Novokuznetsk, Asia__Novosibirsk, Asia__Omsk,
        Asia__Sakhalin, Asia__Srednekolymsk, Asia__Tomsk, Asia__UstNera, Asia__Vladivostok,
        Asia__Yakutsk, Asia__Yekaterinburg, Europe__Astrakhan, Europe__Kaliningrad, Europe__Kirov,
        Europe__Moscow, Europe__Samara, Europe__Saratov, Europe__Ulyanovsk, Europe__Volgograd,
    };
    matches!(
        zone,
        Europe__Kaliningrad
            | Europe__Moscow
            | Europe__Kirov
            | Europe__Volgograd
            | Europe__Astrakhan
            | Europe__Saratov
            | Europe__Ulyanovsk
            | Europe__Samara
            | Asia__Yekaterinburg
            | Asia__Omsk
            | Asia__Novosibirsk
            | Asia__Barnaul
            | Asia__Tomsk
            | Asia__Novokuznetsk
            | Asia__Krasnoyarsk
            | Asia__Irkutsk
            | Asia__Chita
            | Asia__Yakutsk
            | Asia__Khandyga
            | Asia__Vladivostok
            | Asia__UstNera
            | Asia__Magadan
            | Asia__Sakhalin
            | Asia__Srednekolymsk
            | Asia__Kamchatka
            | Asia__Anadyr
    )
}

fn working_days(
    mut day: NaiveDate,
    count: u32,
    is_russia: bool,
    step: fn(NaiveDate, Days) -> Option<NaiveDate>,
) -> NaiveDate {
    let mut left = count;
    while left > 0 {
        let Some(next) = step(day, Days::new(1)) else {
            return day;
        };
        day = next;
        if day.weekday().number_from_monday() <= 5 && !is_holiday(day, is_russia) {
            left -= 1;
        }
    }
    day
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_works_on_new_year_or_at_the_weekend() {
        let day = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).expect("a day");
        // A Wednesday, before the first of January and a weekend.
        let after = |zone| {
            let begin = day(2026, 12, 30);
            working_days(begin, 2, is_russian(zone), NaiveDate::checked_add_days)
        };
        assert_eq!(after(Tz::Europe__Prague), day(2027, 1, 4));
        assert_eq!(after(Tz::Asia__Omsk), day(2027, 1, 11));
    }
}
