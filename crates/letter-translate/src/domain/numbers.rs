//! Numbers with separators, read by the rules of one language and written by
//! those of another.

use std::{borrow::Cow, sync::LazyLock};

use regex::Regex;

use super::catalogue::LanguagePair;

/// A space at which no line is broken.
const GAP: &str = "\u{a0}";
/// Digits between two separators of thousands.
const GROUP: usize = 3;

/// The first number in some words, with its separators.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\d+(?:[.,'’ \u{a0}\u{2009}\u{202f}]\d+)*").expect("it was tested")
});

/// What a separator between digits means.
struct Style {
    thousands: char,
    decimals: char,
}

impl Style {
    fn of(language: &str) -> Self {
        let (thousands, decimals) = match language {
            "en" => (',', '.'),
            _ => ('.', ','),
        };
        Self {
            thousands,
            decimals,
        }
    }
}

/// "12.500 €" of a German mail is "12 500 €" in Russian and "12,500 €" in
/// English. A number that can mean two things, or none, stays as written: who
/// reads it then sees what the sender saw. `is_amount` is for money and
/// percent, which are never the number of a chapter or a version.
pub fn rewritten<'a>(words: &'a str, is_amount: bool, pair: &LanguagePair) -> Cow<'a, str> {
    let Some(number) = NUMBER.find(words) else {
        return words.into();
    };
    match write(number.as_str(), is_amount, pair) {
        None => words.into(),
        Some(new) => {
            let (before, after) = (&words[..number.start()], &words[number.end()..]);
            format!("{before}{new}{after}").into()
        }
    }
}

fn write(number: &str, is_amount: bool, pair: &LanguagePair) -> Option<String> {
    let (whole, decimals) = read(number, is_amount, &Style::of(&pair.from))?;
    let into = Style::of(&pair.to);
    let mut text = match pair.to.as_str() {
        "en" => whole.join(&into.thousands.to_string()),
        // Every language reads a gap in the same way, a dot not.
        _ => whole.join(GAP),
    };
    if let Some(decimals) = decimals {
        text.push(into.decimals);
        text.push_str(decimals);
    }
    Some(text)
}

/// The groups before the decimals, and these. `None` when nothing is sure.
fn read<'a>(
    number: &'a str,
    is_amount: bool,
    from: &Style,
) -> Option<(Vec<&'a str>, Option<&'a str>)> {
    let is_separator = |sign: char| !sign.is_ascii_digit();
    let mut groups: Vec<_> = number.split(is_separator).collect();
    let mut signs: Vec<_> = number.chars().filter(|sign| is_separator(*sign)).collect();
    let last = signs.pop()?;
    // "Room 12 300 people" holds two numbers, and a gap is read alike anywhere.
    if last.is_whitespace() && !is_amount {
        return None;
    }
    if signs.is_empty() {
        let is_group = are_thousands(&groups) && !groups[0].starts_with('0');
        let is_thousands = is_group && (last == from.thousands || !matches!(last, '.' | ','));
        // "1,250 Kč" in a Czech mail: nobody writes three decimals of a crown.
        if is_thousands {
            return Some((groups, None));
        }
        let is_decimal = match last {
            '.' | ',' if is_amount => !is_group,
            // An English "3.5" may be a version, and is understood anywhere.
            '.' => from.decimals == '.' && is_group,
            ',' => from.decimals == ',',
            _ => false,
        };
        let decimals = groups.pop();
        return is_decimal.then_some((groups, decimals));
    }
    if signs.iter().any(|sign| *sign != signs[0]) {
        return None;
    }
    if last == signs[0] {
        return (are_thousands(&groups) && !is_address(number)).then_some((groups, None));
    }
    let decimals = groups.pop();
    (are_thousands(&groups) && matches!(last, '.' | ',')).then_some((groups, decimals))
}

fn are_thousands(groups: &[&str]) -> bool {
    (1..=GROUP).contains(&groups[0].len()) && groups[1..].iter().all(|it| it.len() == GROUP)
}

/// "192.168.100.200" is no sum.
fn is_address(number: &str) -> bool {
    number.parse::<std::net::Ipv4Addr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_means_the_same_in_both_languages() {
        for (from, to, written, expected) in [
            ("de", "ru", "12.500 EUR", "12\u{a0}500 EUR"),
            ("de", "en", "12.500 EUR", "12,500 EUR"),
            ("de", "ru", "€ 2.350,75", "€ 2\u{a0}350,75"),
            ("en", "ru", "$1,299.95", "$1\u{a0}299,95"),
            ("en", "de", "1,250,000 USD", "1\u{a0}250\u{a0}000 USD"),
            ("cs", "en", "1 249,50 Kč", "1,249.50 Kč"),
            ("cs", "ru", "12.450,50 Kč", "12\u{a0}450,50 Kč"),
            ("de", "en", "25.00 €", "25.00 €"),
            ("de", "ru", "1'250.50 CHF", "1\u{a0}250,50 CHF"),
            ("de", "ru", "0,500 €", "0,500 €"),
            // It may be a sum in thousands or one with three decimals.
            ("cs", "ru", "1,250 Kč", "1,250 Kč"),
            ("cs", "ru", "1,2,3 Kč", "1,2,3 Kč"),
        ] {
            let pair = LanguagePair::new(from, to);
            assert_eq!(rewritten(written, true, &pair), expected, "{written}");
        }
    }

    #[test]
    fn a_number_that_is_no_sum_is_left_alone() {
        for (from, to, written, expected) in [
            ("de", "ru", "12.500", "12\u{a0}500"),
            ("de", "en", "1,5", "1.5"),
            ("en", "de", "3.125", "3,125"),
            ("en", "ru", "17.5", "17.5"),
            ("de", "ru", "9.30", "9.30"),
            ("cs", "en", "12 300", "12 300"),
            ("de", "ru", "192.168.100.200", "192.168.100.200"),
            ("en", "ru", "1.2.3", "1.2.3"),
        ] {
            let pair = LanguagePair::new(from, to);
            assert_eq!(rewritten(written, false, &pair), expected, "{written}");
        }
    }
}
