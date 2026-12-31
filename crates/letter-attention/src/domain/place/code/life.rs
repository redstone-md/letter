//! How long a code is good for.

use std::{
    collections::BTreeSet,
    ops::{Range, RangeInclusive},
    sync::LazyLock,
};

use chrono::TimeDelta;

use super::{any, compile};
use crate::domain::{demand::Packs, expression::Expression, mask::within};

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

static TIME: LazyLock<Expression> = LazyLock::new(|| {
    let (mut minutes, mut hours) = (BTreeSet::new(), BTreeSet::new());
    for (_, head) in Packs::shared().heads() {
        minutes.extend(head.units.minute.iter().map(|word| regex::escape(word)));
        hours.extend(head.units.hour.iter().map(|word| regex::escape(word)));
    }
    let either = |words: BTreeSet<String>| Vec::from_iter(words).join("|");
    compile(&format!(
        r"\b(?P<number>\d{{1,3}})[\s-]{{0,2}}(?:(?P<minutes>{})|(?P<hours>{}))\b",
        either(minutes),
        either(hours)
    ))
});

/// "Valid", "expires".
static VALID: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.valid))));

static NAME: LazyLock<Expression> = LazyLock::new(|| {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    compile(&format!(r"\b(?:{code}|{whole})\b"))
});

/// The end of a sentence or of a paragraph.
static END: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"[.!?]\s|\n\s*\n").expect("constant pattern"));

/// The time that the text names for the code at this place, the shortest of
/// several. A support that "answers within 24 hours" says nothing about it.
pub(super) fn stated(text: &str, code: Range<usize>) -> TimeDelta {
    let behind = within(&text[code.end..], BEHIND);
    let before = &text[text.ceil_char_boundary(code.start.saturating_sub(BEFORE))..code.start];
    let (mut said, mut likely) = (Vec::new(), Vec::new());
    for (window, is_behind) in [(before, false), (behind, true)] {
        let count = sentences(window).count();
        for (position, sentence) in sentences(window).enumerate() {
            let holds_code = position == if is_behind { 0 } else { count - 1 };
            let times = times(sentence);
            if VALID.is_match(sentence) {
                said.extend(times);
            } else if holds_code || NAME.is_match(sentence) {
                likely.extend(times.filter(|time| LIKELY.contains(time)));
            }
        }
    }
    let time = said.into_iter().min().or(likely.into_iter().min());
    time.map_or(USUAL, |time| time.clamp(SHORTEST, LONGEST))
}

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let left = rest?;
        let end = END.find_iter(left).next();
        rest = end.as_ref().map(|end| &left[end.end()..]);
        Some(end.map_or(left, |end| &left[..end.start()]))
    })
}

fn times(text: &str) -> impl Iterator<Item = TimeDelta> {
    TIME.captures_iter(text).filter_map(|found| {
        let number: i64 = found.name("number")?.as_str().parse().ok()?;
        Some(if found.name("minutes").is_some() {
            TimeDelta::minutes(number)
        } else {
            TimeDelta::hours(number)
        })
    })
}

pub(super) fn prepare() {
    for pattern in [&TIME, &VALID, &NAME, &END] {
        LazyLock::force(pattern);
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
            let life = stated(text, at..at + 6);
            assert_eq!(life, TimeDelta::minutes(minutes), "{text}");
        }
    }
}
