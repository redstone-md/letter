//! "17:00", "5 pm", "18 часов", with a time zone or without.

mod half;

use chrono::{FixedOffset, NaiveTime};

use super::{clock::Time, relative};
use crate::domain::demand::{Text, Vocabulary};

/// Zones by the letters they are written with, in minutes from UTC.
const ZONES: [(&str, i32); 16] = [
    ("utc", 0),
    ("gmt", 0),
    ("z", 0),
    ("cet", 60),
    ("bst", 60),
    ("cest", 120),
    ("eet", 120),
    ("eest", 180),
    ("msk", 180),
    ("мск", 180),
    ("est", -300),
    ("edt", -240),
    ("cst", -360),
    ("mst", -420),
    ("pst", -480),
    ("pdt", -420),
];

/// Reads a time at word `at`; also returns the word after it.
///
/// `is_expected` is set behind a word such as "at", where "17.30" cannot be
/// a day and "17 hodin" is no span.
pub fn time_at(
    text: &Text,
    words: &Vocabulary,
    at: usize,
    is_expected: bool,
) -> Option<(Time, usize)> {
    let word = text.word(at)?;
    if let Some(found) = is_expected.then(|| half::led(text, words, at)).flatten() {
        return Some(found);
    }
    let next = text.word(at + 1);
    let is_hour = |word: Option<&str>| word.is_some_and(|word| words.hour.has(word));
    let half = |word: Option<&str>| {
        let word = word?;
        let is_after = words.after_noon.has(word);
        (is_after || words.before_noon.has(word)).then_some(if is_after {
            Half::Afternoon
        } else {
            Half::Morning
        })
    };
    let split = word.split_once(':').or_else(|| {
        word.split_once('.')
            .filter(|(_, minutes)| is_expected && minutes.len() == 2)
    });
    let (of_day, mut end) = match split {
        None if words.noon.has(word) => (NaiveTime::from_hms_opt(12, 0, 0)?, at + 1),
        None if is_expected && half::behind(text, words, at).is_some() => {
            half::behind(text, words, at)?
        }
        Some((hour, minutes)) => {
            let minutes = minutes.get(..2).filter(|_| !minutes[2..].contains('.'))?;
            let end = if is_hour(next) { at + 2 } else { at + 1 };
            clock(hour, minutes, half(text.word(end)), end)?
        }
        None if half(next).is_some() => clock(word, "00", half(next), at + 1)?,
        None if is_expected && is_hour(next) => clock(word, "00", None, at + 2)?,
        None => return None,
    };
    let is_short = |word: &str| word.contains('.') && half(Some(word)).is_some();
    if text.word(end) == Some(".") && text.word(end - 1).is_some_and(is_short) {
        end += 1;
    }
    // "17:00Z"; behind a space it is the Czech "z".
    let is_apart =
        |name: &str| name == "z" && text.tokens()[end - 1].end != text.tokens()[end].start;
    let zone = text.word(end).and_then(|word| {
        ZONES
            .iter()
            .find(|(name, _)| *name == word && !is_apart(name))
    });
    let offset = zone.and_then(|(_, minutes)| FixedOffset::east_opt(minutes * 60));
    if zone.is_some() {
        end += 1;
    }
    Some((Time { of_day, offset }, end))
}

/// "Tomorrow by ten", "завтра к 10": an hour without a sign that it is one.
/// Small hours are meant for the afternoon.
pub fn bare_hour(text: &Text, words: &Vocabulary, at: usize) -> Option<(Time, usize)> {
    let word = text.word(at)?;
    let is_other = |next: &str| {
        let is_sum =
            next.starts_with(|sign: char| sign.is_ascii_digit() || "%€$£₽₴".contains(sign));
        let units = [&words.minute, &words.day, &words.week, &words.month];
        is_sum || units.iter().any(|unit| unit.has(next))
    };
    if text.word(at + 1).is_some_and(is_other) {
        return None;
    }
    let digits = word.parse().ok().filter(|_| word.len() <= 2);
    let hour: u32 = digits.or_else(|| relative::number_word(text, words, at))?;
    let hour = if (1..=6).contains(&hour) {
        hour + 12
    } else {
        hour
    };
    let of_day = NaiveTime::from_hms_opt(hour, 0, 0)?;
    let time = Time {
        of_day,
        offset: None,
    };
    Some((time, at + 1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    Morning,
    Afternoon,
}

fn clock(hour: &str, minutes: &str, half: Option<Half>, end: usize) -> Option<(NaiveTime, usize)> {
    let hour: u32 = hour.parse().ok().filter(|_| hour.len() <= 2)?;
    let minutes = minutes.parse().ok()?;
    let (hour, end) = match half {
        Some(Half::Afternoon) if hour < 12 => (hour + 12, end + 1),
        Some(Half::Morning) if hour == 12 => (0, end + 1),
        Some(_) => (hour, end + 1),
        None => (hour, end),
    };
    // "до 24:00" is the end of the day.
    let time = match (hour, minutes) {
        (24, 0) => NaiveTime::from_hms_opt(23, 59, 0),
        _ => NaiveTime::from_hms_opt(hour, minutes, 0),
    };
    Some((time?, end))
}
