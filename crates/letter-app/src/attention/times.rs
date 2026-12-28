//! Days as the lists of waiting mail say them, and times as people type them.

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveTime, Utc, Weekday};
use rust_i18n::t;

use crate::shared::{
    calendar::{MORNING, local},
    dates::DateLabel,
};

/// `today`, `tomorrow`, `Thu`, `4 Jan`.
pub fn back_words(at: DateTime<Utc>) -> String {
    let date = DateLabel::new(at);
    let days = (date.date() - Local::now().date_naive()).num_days();
    match days {
        ..=0 => t!("waiting.today").into_owned(),
        1 => t!("waiting.tomorrow").into_owned(),
        2..7 => date.weekday(),
        _ => date.short(),
    }
}

/// Names of days that may be typed, also cut short.
const DAYS: [(&[&str], Weekday); 7] = [
    (&["monday", "понедельник", "пн"], Weekday::Mon),
    (&["tuesday", "вторник", "вт"], Weekday::Tue),
    (&["wednesday", "среда", "среду", "ср"], Weekday::Wed),
    (&["thursday", "четверг", "чт"], Weekday::Thu),
    (&["friday", "пятница", "пятницу", "пт"], Weekday::Fri),
    (&["saturday", "суббота", "субботу", "сб"], Weekday::Sat),
    (&["sunday", "воскресенье", "вс"], Weekday::Sun),
];

const MONTHS: [&[&str]; 12] = [
    &["jan", "янв"],
    &["feb", "фев"],
    &["mar", "мар"],
    &["apr", "апр"],
    &["may", "мая", "май"],
    &["jun", "июн"],
    &["jul", "июл"],
    &["aug", "авг"],
    &["sep", "сен"],
    &["oct", "окт"],
    &["nov", "ноя"],
    &["dec", "дек"],
];

/// Reads `18:30`, `fri 9:00`, `14 Feb`, `14.02.2027 9:00`, `2027-02-14`,
/// `tomorrow`. A day without a time means the morning, a time without a day the
/// next time the clock shows it. `None` when it is anything else.
pub fn read_time(text: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let today = now.with_timezone(&Local).date_naive();
    let text = text.to_lowercase();
    let words = text.split(|sign: char| sign.is_whitespace() || sign == ',');
    let mut day = None;
    let mut time = None;
    let mut number = None;
    for word in words.filter(|word| !word.is_empty()).take(8) {
        if let Some(clock) = read_clock(word) {
            time = Some(clock);
        } else if let Some(date) = read_date(word, today).or_else(|| read_day(word, today)) {
            day = Some(date);
        } else if let Some(month) = month_of(word) {
            day = Some(next_date(number.take()?, month, today)?);
        } else if let Ok(count) = word.parse::<u32>() {
            // "14 Feb 2027": the year follows the month.
            match day.filter(|_| (2000..3000).contains(&count)) {
                Some(date) => {
                    let date: NaiveDate = date;
                    day = Some(date.with_year(count.try_into().ok()?)?);
                }
                None => number = Some(count),
            }
        } else if !matches!(word, "at" | "on" | "в" | "во" | "г") {
            return None;
        }
    }
    if number.is_some() {
        return None;
    }
    match (day, time) {
        (Some(day), time) => Some(local(day, time.unwrap_or(MORNING))),
        (None, Some(time)) => {
            let at = local(today, time);
            let is_ahead = at > now;
            Some(if is_ahead {
                at
            } else {
                local(today.checked_add_days(Days::new(1))?, time)
            })
        }
        (None, None) => None,
    }
}

fn read_clock(word: &str) -> Option<NaiveTime> {
    let (hour, minute) = word.split_once(':')?;
    NaiveTime::from_hms_opt(hour.parse().ok()?, minute.parse().ok()?, 0)
}

/// `14.02`, `14.02.2027`, `2027-02-14`.
fn read_date(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    if let Ok(date) = NaiveDate::parse_from_str(word, "%Y-%m-%d") {
        return Some(date);
    }
    let parts: Vec<_> = word.trim_end_matches('.').split('.').collect();
    let (day, month) = (parts.first()?.parse().ok()?, parts.get(1)?.parse().ok()?);
    match parts.get(2) {
        Some(year) => {
            let year: i32 = year.parse().ok()?;
            let year = if year < 100 { year + 2000 } else { year };
            NaiveDate::from_ymd_opt(year, month, day)
        }
        None => next_date(day, month, today),
    }
}

fn read_day(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    match word {
        "today" | "сегодня" => return Some(today),
        "tomorrow" | "завтра" => return today.checked_add_days(Days::new(1)),
        _ => {}
    }
    if word.chars().count() < 2 {
        return None;
    }
    let is_it = |names: &[&str]| names.iter().any(|name| name.starts_with(word));
    let (_, weekday) = DAYS.iter().find(|(names, _)| is_it(names))?;
    let ahead = (weekday.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
    today.checked_add_days(Days::new(u64::from(if ahead == 0 { 7 } else { ahead })))
}

fn month_of(word: &str) -> Option<u32> {
    let is_it = |names: &[&str]| names.iter().any(|name| word.starts_with(name));
    let index = MONTHS.iter().position(|names| is_it(names))?;
    u32::try_from(index + 1).ok()
}

/// The next time this date comes, today included.
fn next_date(day: u32, month: u32, today: NaiveDate) -> Option<NaiveDate> {
    (0..=4)
        .filter_map(|years| NaiveDate::from_ymd_opt(today.year() + years, month, day))
        .find(|date| *date >= today)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_as_people_write_them() {
        let date = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap();
        let clock = |hour, minute| NaiveTime::from_hms_opt(hour, minute, 0).unwrap();
        // A Monday, 12:00.
        let now = local(date(2026, 12, 28), clock(12, 0));
        let cases = [
            ("18:30", date(2026, 12, 28), clock(18, 30)),
            ("9:00", date(2026, 12, 29), clock(9, 0)),
            ("fri, 8:15", date(2027, 1, 1), clock(8, 15)),
            ("в пт, 8:15", date(2027, 1, 1), clock(8, 15)),
            ("monday", date(2027, 1, 4), clock(9, 0)),
            ("14 Feb", date(2027, 2, 14), clock(9, 0)),
            ("14 февраля 2028 7:05", date(2028, 2, 14), clock(7, 5)),
            ("14.02 10:00", date(2027, 2, 14), clock(10, 0)),
            ("29.02", date(2028, 2, 29), clock(9, 0)),
            ("2027-03-01", date(2027, 3, 1), clock(9, 0)),
            ("завтра", date(2026, 12, 29), clock(9, 0)),
        ];
        for (text, day, time) in cases {
            assert_eq!(read_time(text, now), Some(local(day, time)), "{text}");
        }
        for text in [
            "",
            "soon",
            "thanks",
            "14",
            "25:00",
            "31.02.2027",
            "feb",
            "\u{202e}9:00x",
        ] {
            assert_eq!(read_time(text, now), None, "{text}");
        }
    }
}
