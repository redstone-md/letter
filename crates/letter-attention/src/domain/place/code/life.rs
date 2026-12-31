//! How long a code is good for.

use std::{collections::BTreeSet, ops::Range, sync::LazyLock};

use chrono::TimeDelta;

use super::compile;
use crate::domain::{demand::Packs, expression::Expression, mask::within};

/// For a mail that names no time. Most codes end between five and fifteen
/// minutes.
const USUAL: TimeDelta = TimeDelta::minutes(15);
/// "It is valid for 1 minute" speaks of another code, and nobody needs one
/// after a day.
const SHORTEST: TimeDelta = TimeDelta::minutes(2);
const LONGEST: TimeDelta = TimeDelta::hours(24);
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

/// The time that the text names for the code at this place.
pub(super) fn stated(text: &str, code: Range<usize>) -> TimeDelta {
    let behind = within(&text[code.end..], BEHIND);
    let before = &text[text.ceil_char_boundary(code.start.saturating_sub(BEFORE))..code.start];
    let time = first_time(behind).or_else(|| first_time(before));
    time.map_or(USUAL, |time| time.clamp(SHORTEST, LONGEST))
}

fn first_time(text: &str) -> Option<TimeDelta> {
    TIME.captures_iter(text).find_map(|found| {
        let number: i64 = found.name("number")?.as_str().parse().ok()?;
        Some(if found.name("minutes").is_some() {
            TimeDelta::minutes(number)
        } else {
            TimeDelta::hours(number)
        })
    })
}

pub(super) fn prepare() {
    LazyLock::force(&TIME);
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
            ("482913. Resend it after 1 minute.", 2),
            ("482913. Valid for 96 hours.", 24 * 60),
        ] {
            let at = text.find("482913").expect("the code");
            let life = stated(text, at..at + 6);
            assert_eq!(life, TimeDelta::minutes(minutes), "{text}");
        }
    }
}
