//! Days as the lists of waiting mail say them, and times as people type them.

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveTime, Utc};
use letter_core::fold;
use letter_language::{Language, Shape};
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

/// A longer text is no time.
const MOST_WORDS: usize = 8;

/// Reads `18:30`, `fri 9:00`, `14 Feb`, `14.02.2027 9:00`, `2027-02-14`,
/// `tomorrow`, with the words of this language or English ones. A day without a
/// time means the morning, a time without a day the next time the clock shows
/// it. `None` when it is anything else.
pub fn read_time(text: &str, now: DateTime<Utc>, language: Language) -> Option<DateTime<Utc>> {
    let today = now.with_timezone(&Local).date_naive();
    let known = Vocabulary([language, Language::ENGLISH]);
    let text = text.to_lowercase();
    let words = text.split(|sign: char| sign.is_whitespace() || sign == ',');
    let (mut day, mut time) = (None, None);
    let (mut number, mut month) = (None, None);
    for word in words.filter(|word| !word.is_empty()).take(MOST_WORDS) {
        if let Some(date) = read_date(word, today).or_else(|| known.date(word, today)) {
            day = Some(date);
        } else if let Some(clock) = read_clock(word) {
            time = Some(clock);
        } else if let Ok(count) = word.trim_end_matches('.').parse::<u32>() {
            match (day, number, month.take()) {
                // "14 Feb 2027": the year follows the month.
                (Some(date), ..) if (2000..3000).contains(&count) => {
                    let date: NaiveDate = date;
                    day = Some(date.with_year(count.try_into().ok()?)?);
                }
                // "Feb 14".
                (_, None, Some(month)) => day = Some(next_date(count, month, today)?),
                // "14. 2."
                (_, Some(first), _) => {
                    day = Some(next_date(first, count, today)?);
                    number = None;
                }
                _ => number = Some(count),
            }
        } else if let Some(named) = known.month(word).filter(|_| number.is_some()) {
            day = Some(next_date(number.take()?, named, today)?);
        } else if let Some(date) = known.day(word, today) {
            day = Some(date);
        } else if let Some(named) = known.month(word) {
            month = Some(named);
        } else if !known.is_small(word) {
            return None;
        }
    }
    if number.is_some() || month.is_some() {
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

/// The words of the languages that a time may be typed in.
struct Vocabulary([Language; 2]);

impl Vocabulary {
    fn is_said(&self, key: &str, word: &str) -> bool {
        let word = fold(word.trim_end_matches('.'));
        self.0.iter().any(|language| {
            let words = t!(key, locale = language.tag());
            words.split_whitespace().any(|known| fold(known) == word)
        })
    }

    /// `at`, `on`, and what else stands beside a time without a meaning.
    fn is_small(&self, word: &str) -> bool {
        let mut languages = self.0.iter();
        self.is_said("later.small_words", word)
            || languages.any(|language| language.rules().is_date_filler(word))
    }

    /// `02-14` in Lithuanian. Elsewhere it may as well be the other way round.
    fn date(&self, word: &str, today: NaiveDate) -> Option<NaiveDate> {
        let (month, day) = word.split_once('-')?;
        let date = next_date(day.parse().ok()?, month.parse().ok()?, today)?;
        let rules = self.0[0].rules();
        let shown = rules.date(Shape::ShortDay, date.and_time(MORNING));
        (shown == word).then_some(date)
    }

    fn month(&self, word: &str) -> Option<u32> {
        let mut languages = self.0.iter();
        languages.find_map(|language| language.rules().month_named(word))
    }

    fn day(&self, word: &str, today: NaiveDate) -> Option<NaiveDate> {
        if self.is_said("waiting.today", word) {
            return Some(today);
        }
        if self.is_said("waiting.tomorrow", word) {
            return today.checked_add_days(Days::new(1));
        }
        let mut languages = self.0.iter();
        let weekday = languages.find_map(|language| language.rules().weekday_named(word))?;
        let from_monday = |day: chrono::Weekday| day.num_days_from_monday();
        let ahead = (from_monday(weekday) + 7 - from_monday(today.weekday())) % 7;
        today.checked_add_days(Days::new(u64::from(if ahead == 0 { 7 } else { ahead })))
    }
}

/// `18:30`, `18.30` or `18h30`. What can be a date was read as one.
fn read_clock(word: &str) -> Option<NaiveTime> {
    let (hour, minute) = word.split_once([':', '.', 'h'])?;
    let minute = match minute {
        "" if word.ends_with('h') => 0,
        minute if minute.len() == 2 => minute.parse().ok()?,
        _ => return None,
    };
    NaiveTime::from_hms_opt(hour.parse().ok()?, minute, 0)
}

/// `14.02`, `14.02.2027`, `14/2`, `2027-02-14`.
fn read_date(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    if let Ok(date) = NaiveDate::parse_from_str(word, "%Y-%m-%d") {
        return Some(date);
    }
    let parts: Vec<_> = word.trim_end_matches('.').split(['.', '/']).collect();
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

/// The next time this date comes, today included.
fn next_date(day: u32, month: u32, today: NaiveDate) -> Option<NaiveDate> {
    (0..=4)
        .filter_map(|years| NaiveDate::from_ymd_opt(today.year() + years, month, day))
        .find(|date| *date >= today)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn language(tag: &str) -> Language {
        Language::from_tag(tag).expect("a language of the list")
    }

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
            let read = read_time(text, now, language("ru"));
            assert_eq!(read, Some(local(day, time)), "{text}");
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
            assert_eq!(read_time(text, now, language("ru")), None, "{text}");
        }
    }

    #[test]
    fn every_language_reads_the_dates_that_it_shows() {
        let now = local(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(), MORNING);
        let mut wrong = Vec::new();
        for language in Language::all() {
            for month in 1..=12 {
                let day = NaiveDate::from_ymd_opt(2027, month, 14).unwrap();
                for shape in [Shape::Day, Shape::ShortDay] {
                    let shown = language.rules().date(shape, day.and_time(MORNING));
                    // Basque adds an ending to the number.
                    let read = read_time(&shown.replace("(a)", ""), now, language);
                    if read != Some(local(day, MORNING)) {
                        wrong.push(format!("{language:?}: {shown}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_date_may_be_typed_in_the_language_of_the_interface() {
        let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let now = local(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(), noon);
        let february = NaiveDate::from_ymd_opt(2027, 2, 14).unwrap();
        for (tag, text) in [
            ("de", "14. Februar"),
            ("cs", "14. února 2027"),
            ("cs", "14. 2."),
            ("hu", "febr. 14."),
            ("ca", "14 febrer"),
            ("el", "14 Φεβρουαρίου"),
            ("el", "14 φεβ"),
            ("tr", "14 Şubat"),
            ("fr", "14/2"),
            ("pl", "14 lutego"),
            ("lt", "vasario 14"),
        ] {
            let read = read_time(text, now, language(tag));
            assert_eq!(read, Some(local(february, MORNING)), "{tag}: {text}");
        }
        let friday = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let half_past_two = NaiveTime::from_hms_opt(14, 30, 0).unwrap();
        for (tag, text) in [
            ("fr", "vendredi 14h30"),
            ("fi", "perjantai 14.30"),
            ("el", "Παρασκευή, 14:30"),
            ("uk", "п'ятниця 14:30"),
        ] {
            let read = read_time(text, now, language(tag));
            assert_eq!(read, Some(local(friday, half_past_two)), "{tag}: {text}");
        }
    }
}
