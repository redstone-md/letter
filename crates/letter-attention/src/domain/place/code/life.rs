//! How long a code is good for.

use std::{
    collections::BTreeSet,
    ops::{Range, RangeInclusive},
    sync::LazyLock,
};

use chrono::TimeDelta;

use super::{any_name, sentences::sentences, whole_words, words::compile};
use crate::domain::{
    demand::Packs,
    expression::Expression,
    mask::within,
    wording::{List, Part, Phrase, Text, is_word},
};

/// For a mail that names no time. Most codes end between five and fifteen
/// minutes.
const USUAL: TimeDelta = TimeDelta::minutes(15);
/// "It is valid for 1 minute" speaks of another code, and nobody needs one
/// after a day.
const SHORTEST: TimeDelta = TimeDelta::minutes(2);
const LONGEST: TimeDelta = TimeDelta::hours(24);
/// "Use this code within 10 minutes" does not speak of validity, so only a usual
/// time is believed. "Ask for a new code after 1 minute" is none.
const LIKELY: RangeInclusive<TimeDelta> = TimeDelta::minutes(5)..=TimeDelta::minutes(60);
/// Bytes behind the code, and before it.
const BEHIND: usize = 400;
const BEFORE: usize = 200;
/// A time with its unit is no longer, nor are the words beside it.
const NEAR: usize = 60;

/// "10 minutes", in Romanian "20 de minute".
static TIME: LazyLock<Expression> = LazyLock::new(|| {
    let (mut minutes, mut hours) = (BTreeSet::new(), BTreeSet::new());
    for (_, head) in Packs::shared().heads() {
        minutes.extend(head.units.minute.iter().map(|word| regex::escape(word)));
        hours.extend(head.units.hour.iter().map(|word| regex::escape(word)));
    }
    let either = |words: BTreeSet<String>| Vec::from_iter(words).join("|");
    compile(&format!(
        r"^(?P<number>\d{{1,3}})[\s-]{{0,2}}(?:de\s+)?(?:(?P<minutes>{})|(?P<hours>{}))\b",
        either(minutes),
        either(hours)
    ))
});

/// "Within 10 minutes", "10 perc múlva": "within" beside a time.
static WITHIN_BEFORE: LazyLock<Phrase> =
    LazyLock::new(|| Phrase::new(&format!(r"\b{}\s+$", List::Within)));
static WITHIN_BEHIND: LazyLock<Phrase> =
    LazyLock::new(|| Phrase::new(&format!(r"^\w*\s+{}\b", List::Within)));

/// "Valid", "expires".
static VALID: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Valid));

static NAME: LazyLock<Phrase> = LazyLock::new(|| whole_words(any_name()));

/// The times that a text names around a code.
#[derive(Default)]
struct Times {
    /// Beside a word such as "valid" or "expires".
    said: Vec<TimeDelta>,
    /// In a sentence about the code, or in the one directly behind it: "You have
    /// 30 minutes".
    likely: Vec<TimeDelta>,
}

impl Times {
    fn around(text: &Text<'_>, code: Range<usize>) -> Self {
        let whole = text.as_str();
        let until = code.end + within(&whole[code.end..], BEHIND).len();
        let from = whole.ceil_char_boundary(code.start.saturating_sub(BEFORE));
        let (before, behind) = (text.part(from..code.start), text.part(code.end..until));
        let mut found = Self::default();
        let before = sentences(before);
        let last = before.len() - 1;
        for (position, sentence) in before.into_iter().enumerate() {
            found.read(sentence, position == last);
        }
        // A code at the end of its sentence leaves an empty rest of it.
        for (position, sentence) in sentences(behind).into_iter().enumerate() {
            found.read(sentence, position <= 1);
        }
        found
    }

    fn read(&mut self, sentence: Part<'_>, is_near: bool) {
        let mut times = times(sentence.as_str()).peekable();
        if times.peek().is_none() {
            return;
        }
        if VALID.is_match(sentence) {
            self.said.extend(times);
        } else if is_near || NAME.is_match(sentence) {
            self.likely
                .extend(times.filter(|time| LIKELY.contains(time)));
        }
    }
}

/// The time that the text names for the code at this place, the shortest of
/// several. A support that "answers within 24 hours" says nothing about it.
pub(super) fn stated(text: &Text<'_>, code: Range<usize>) -> TimeDelta {
    let times = Times::around(text, code);
    let time = times
        .said
        .into_iter()
        .min()
        .or(times.likely.into_iter().min());
    time.map_or(USUAL, |time| time.clamp(SHORTEST, LONGEST))
}

/// "You have 30 minutes."
pub(super) fn names_minutes(sentence: &str) -> bool {
    times(sentence).any(|time| LIKELY.contains(&time))
}

/// Whether the mail says that the code ends so soon.
pub(super) fn ends_within_the_hour(text: &Text<'_>, code: Range<usize>) -> bool {
    let said = Times::around(text, code).said;
    said.into_iter().any(|time| time <= TimeDelta::hours(1))
}

/// Whether the mail says that so little time is left: "You have 15 minutes",
/// "enter it within 10 minutes".
pub(super) fn leaves_minutes(text: &Text<'_>, code: Range<usize>) -> bool {
    let whole = text.as_str();
    let from = whole.ceil_char_boundary(code.start.saturating_sub(BEFORE));
    let until = code.end + within(&whole[code.end..], BEHIND).len();
    times_at(&whole[from..until]).any(|(at, time)| {
        let (start, end) = (from + at.start, from + at.end);
        let before = whole
            .ceil_char_boundary(start.saturating_sub(NEAR))
            .max(from);
        let behind = whole.floor_char_boundary(end + NEAR).min(until);
        (SHORTEST..=TimeDelta::hours(1)).contains(&time)
            && (WITHIN_BEFORE.is_match(text.part(before..start))
                || WITHIN_BEHIND.is_match(text.part(end..behind)))
    })
}

fn times(text: &str) -> impl Iterator<Item = TimeDelta> {
    times_at(text).map(|(_, time)| time)
}

/// The times of a text with their places. The pattern is long, so it is only
/// asked where a number begins.
fn times_at(text: &str) -> impl Iterator<Item = (Range<usize>, TimeDelta)> {
    let mut before = None;
    let beginnings = text.char_indices().filter(move |(_, sign)| {
        let is_inside = before.replace(*sign).is_some_and(is_word);
        sign.is_numeric() && !is_inside
    });
    beginnings.filter_map(|(at, _)| {
        let found = TIME.captures(within(&text[at..], NEAR))?;
        let number: i64 = found.name("number")?.as_str().parse().ok()?;
        let time = if found.name("minutes").is_some() {
            TimeDelta::minutes(number)
        } else {
            TimeDelta::hours(number)
        };
        Some((at..at + found.get(0)?.end(), time))
    })
}

pub(super) fn prepare() {
    LazyLock::force(&TIME);
    for phrase in [&VALID, &NAME, &WITHIN_BEFORE, &WITHIN_BEHIND] {
        LazyLock::force(phrase);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_a_code_is_read_or_assumed() {
        for (text, minutes) in [
            ("Your code is 482913.", 15),
            ("Your code is 482913. It is valid for 10 minutes.", 10),
            ("Within 1 hour enter the code 482913.", 60),
            ("Код 482913 действует 5 минут.", 5),
            ("Kód 482913 platí 30 minut.", 30),
            ("482913. Resend it after 1 minute.", 15),
            ("482913. Ask for a new code after 1 minute.", 15),
            ("482913 must be entered within 10 minutes.", 10),
            ("482913. It is valid for\n10 minutes. Help: 24 hours.", 10),
            (
                "482913. Support within 24 hours. The code is valid for 5 minutes.",
                5,
            ),
            (
                "482913. If you did not ask for a code, contact us within 24 hours.",
                15,
            ),
            ("482913. Podpora 24 hodin denně. Platí 5 minut.", 5),
            ("482913. Поддержка работает 24 часа.", 15),
            ("482913. 24 Stunden Hotline.", 15),
            ("Requested 24 hours ago. Your sign-in code is 482913.", 15),
            (
                "482913. Valid for 24 hours. The link expires in 30 minutes.",
                30,
            ),
            ("482913. Valid for 96 hours.", 24 * 60),
        ] {
            let at = text.find("482913").expect("the code");
            let life = stated(&Text::new(text), at..at + 6);
            assert_eq!(life, TimeDelta::minutes(minutes), "{text}");
        }
    }
}
