//! "Halb fünf", "half past five", "cinq heures et demie".

use chrono::NaiveTime;

use super::super::clock::Time;
use crate::domain::demand::{Text, Vocabulary};

/// "Hanner awr wedi pump": how many short words may stand before the hour.
const BETWEEN: usize = 3;
const SHORT: usize = 5;
/// Before this hour nobody waits for an answer: "half past four" is one of the
/// afternoon.
const MORNING: u32 = 7;

/// A half hour named before the hour.
pub(super) fn led(text: &Text, words: &Vocabulary, at: usize) -> Option<(Time, usize)> {
    let word = text.word(at)?;
    // "Полпятого" is written as one word.
    let glued = || {
        let hours = (1u32..).zip(&words.hours);
        let mut named = hours.filter(|(_, names)| names.has_end_of(word, &words.half_to));
        named.next().map(|(hour, _)| hour)
    };
    let is_past = words.half_past.has(word);
    if !is_past && !words.half_to.has(word) {
        return Some((time(glued()?, false, None)?, at + 1));
    }
    let end = text.sentence(text.tokens()[at].sentence).end;
    for next in at + 1..end.min(at + 2 + BETWEEN) {
        if let Some(hour) = hour(words, text.word(next)?) {
            let half = text.word(next + 1).and_then(|word| part(words, word));
            let end = next + 1 + usize::from(half.is_some());
            return Some((time(hour, is_past, half)?, end));
        }
        if text.word(next)?.chars().count() > SHORT {
            return None;
        }
    }
    None
}

/// A half hour named behind the hour.
pub(super) fn behind(text: &Text, words: &Vocabulary, at: usize) -> Option<(NaiveTime, usize)> {
    let hour = hour(words, text.word(at)?)?;
    let is_hour = text.word(at + 1).is_some_and(|word| words.hour.has(word));
    let next = at + 1 + usize::from(is_hour);
    // One "and" may stand between.
    let found = (next..next + 2).find(|index| {
        let word = text.word(*index);
        word.is_some_and(|word| words.half_behind.has(word))
    })?;
    if found > next && text.word(next)?.chars().count() > 2 {
        return None;
    }
    let half = text.word(found + 1).and_then(|word| part(words, word));
    let end = found + 1 + usize::from(half.is_some());
    Some((time(hour, true, half)?.of_day, end))
}

fn part(words: &Vocabulary, word: &str) -> Option<bool> {
    let is_after = words.after_noon.has(word);
    (is_after || words.before_noon.has(word)).then_some(is_after)
}

/// `is_past`: half past the hour and not half an hour before it.
fn time(hour: u32, is_past: bool, is_afternoon: Option<bool>) -> Option<Time> {
    let start = if is_past { hour } else { hour.checked_sub(1)? };
    let is_late = is_afternoon.unwrap_or(start < MORNING);
    let start = if is_late && start < 12 {
        start + 12
    } else {
        start
    };
    let of_day = NaiveTime::from_hms_opt(start, 30, 0)?;
    Some(Time {
        of_day,
        offset: None,
    })
}

fn hour(words: &Vocabulary, word: &str) -> Option<u32> {
    if let Ok(hour) = word.parse() {
        return (1..=24).contains(&hour).then_some(hour);
    }
    let named = (1u32..).zip(&words.hours);
    let counted = (1u32..).zip(&words.numbers);
    let mut known = named.chain(counted);
    if let Some((hour, _)) = known.find(|(_, names)| names.has(word)) {
        return Some(hour);
    }
    let mut larger = words.more_numbers.iter();
    let known = larger.find(|(hour, names)| *hour <= 12 && names.has(word));
    known.map(|(hour, _)| *hour)
}
