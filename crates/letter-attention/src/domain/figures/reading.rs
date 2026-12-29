//! Finds the numbers that are values, and times of the day. Dates, addresses,
//! years and references are none and are left out by their form.

use letter_core::{Alternative, SectionKind, SourceRange};
use sha2::{Digest, Sha256};

use super::units::{is_currency, is_day_and_month, is_money, is_unit};
use crate::model::figure::{Figure, FoundFigure};

/// Of a long text only the beginning is searched.
const MAX_BYTES: usize = 32 * 1024;
const MOST: usize = 40;
/// Longer numbers are references.
const MOST_DIGITS: usize = 9;
const GROUP: usize = 3;
const DECIMALS: usize = 3;
/// Keeps "1 962" from looking like a year.
const BETWEEN_GROUPS: char = '\u{a0}';
/// A time of the day is so much more than its minutes. No other value is.
pub(super) const TIMES: i64 = 1_000_000_000_000;
/// Four bare digits between these are a year more often than a value, and the
/// year of a footer changes once for every sender.
const YEARS: std::ops::RangeInclusive<&str> = "1900"..="2100";

/// A word of a line and where it starts.
pub(crate) type Word<'t> = (usize, &'t str);

/// The values of the new text of a mail.
pub(crate) fn figures(part: &Alternative) -> Vec<FoundFigure> {
    let mut left = MAX_BYTES;
    let mut found = Vec::new();
    for (offset, piece) in part.pieces(SectionKind::Newest) {
        let piece = super::super::mask::within(piece, left);
        left -= piece.len();
        let mut at = offset;
        for line in piece.split_inclusive('\n') {
            for (figure, start, end) in of_line(line) {
                if found.len() == MOST {
                    return found;
                }
                let source = SourceRange {
                    part: part.kind.into(),
                    start: at + start,
                    end: at + end,
                };
                found.push(FoundFigure { figure, source });
            }
            at += line.len();
        }
    }
    found
}

/// The figures of a line with the bytes from the word before to the word after.
fn of_line(line: &str) -> Vec<(Figure, usize, usize)> {
    let words = words_of(line);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some((_, word)) = words.get(at) {
        let first = at;
        at += 1;
        if !word.contains(|sign: char| sign.is_ascii_digit()) {
            continue;
        }
        if words
            .get(at)
            .is_some_and(|(_, next)| is_day_and_month(word, next))
        {
            at += 1;
            continue;
        }
        let mut number = (*word).to_owned();
        while is_open_group(&number) && words.get(at).is_some_and(|(_, next)| is_group(next)) {
            number.push(BETWEEN_GROUPS);
            number.push_str(words[at].1);
            at += 1;
        }
        if is_bare_year(&number) && !is_counted(&words, first, at) {
            continue;
        }
        let Some((value, unit)) = time(&number).or_else(|| value(&number)) else {
            continue;
        };
        let has_own_unit = !unit.is_empty();
        let mut label = first.checked_sub(1);
        let mut after = words.get(at).filter(|_| unit.is_empty());
        let mut unit = after.map_or(unit, |(_, word)| name(word));
        // "Total: EUR 500 Lipa" and "Total: 500 EUR" are one place.
        let is_leading = |at: &usize| {
            let is_taken = at
                .checked_sub(1)
                .is_some_and(|at| words[at].1.contains(|sign: char| sign.is_ascii_digit()));
            is_unit(words[*at].1) && !is_taken
        };
        if let Some(leading) = label.filter(is_leading).filter(|_| !has_own_unit) {
            unit = name(words[leading].1);
            label = leading.checked_sub(1);
            after = None;
        }
        let mut before = label.map_or(String::new(), |at| name(words[at].1));
        if before.is_empty() && unit.is_empty() {
            before = signs_beside(&words, first, at);
        }
        if before.is_empty() && unit.is_empty() {
            continue;
        }
        let place = digest(&format!("{before} # {unit}"));
        let from = words[label.unwrap_or(first.saturating_sub(1))].0;
        let (last, word) = words[if after.is_some() { at } else { at - 1 }];
        found.push((Figure { place, value }, from, last + word.len()));
    }
    found
}

pub(crate) fn words_of(line: &str) -> Vec<Word<'_>> {
    let mut at = 0;
    let words = line.split_whitespace().map(|word| {
        let start = at + line[at..].find(word).unwrap_or_default();
        at = start + word.len();
        (start, word)
    });
    words.collect()
}

/// Whether the words of a figure say that it is money.
pub(super) fn is_amount(quote: &str) -> bool {
    quote.contains(is_money) || quote.split_whitespace().any(is_currency)
}

/// The letters of a word, for "GB)" and "GB," are one unit.
fn name(word: &str) -> String {
    let letters = word
        .chars()
        .filter(|sign| sign.is_alphabetic() || *sign == '%');
    letters.flat_map(char::to_lowercase).collect()
}

fn digest(text: &str) -> u32 {
    let hash = Sha256::digest(text.as_bytes());
    let four = hash.first_chunk().copied().unwrap_or_default();
    u32::from_le_bytes(four)
}

/// "1" of "1 962", which goes on in the next word.
fn is_open_group(number: &str) -> bool {
    let digits = number.trim_start_matches(['-', '−', '(']);
    let mut groups = digits.split(BETWEEN_GROUPS);
    let is_first = |group: &str| (1..=GROUP).contains(&group.len()) && !group.starts_with('0');
    groups.next().is_some_and(is_first)
        && digits
            .chars()
            .all(|sign| sign.is_ascii_digit() || sign == BETWEEN_GROUPS)
}

/// "962" or "962,50".
fn is_group(word: &str) -> bool {
    let digits = word.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &word[digits..];
    digits == GROUP && !rest.contains([':', '/', '-']) && !rest.starts_with(char::is_alphabetic)
}

/// "2026" and "$2026" are both bare here, "2026GB" is not.
fn is_bare_year(word: &str) -> bool {
    let digits = word.trim_matches(|sign: char| !sign.is_alphanumeric());
    digits.len() == 4 && YEARS.contains(&digits)
}

/// Whether four digits are a value and no year: "2026 EUR", "$2026", "Files:
/// 1950". Never in the line of a copyright.
fn is_counted(words: &[Word<'_>], at: usize, next: usize) -> bool {
    let is_copyright = |(_, word): &Word<'_>| {
        word.contains('©') || ["(c)", "copyright"].contains(&word.to_lowercase().as_str())
    };
    if words.iter().any(is_copyright) {
        return false;
    }
    let before = at.checked_sub(1).map(|at| words[at].1);
    let after = words.get(next).map(|(_, word)| *word);
    let is_labelled = before.is_some_and(|word| word.ends_with(':')) && after.is_none();
    is_labelled
        || words[at].1.contains(is_money)
        || before.is_some_and(is_unit)
        || after.is_some_and(is_unit)
}

/// "₴" of "2 400 ₴", where no word names the place.
fn signs_beside(words: &[Word<'_>], first: usize, next: usize) -> String {
    let beside = first.saturating_sub(1)..words.len().min(next + 1);
    let signs = words[beside].iter().flat_map(|(_, word)| word.chars());
    signs.filter(|sign| is_money(*sign)).take(1).collect()
}

/// "08:52" in minutes, above all values.
fn time(word: &str) -> Option<(i64, String)> {
    let word = word.trim_matches(['(', ')', '[', ']', ',', ';', '.', '!', '?']);
    let (hour, minute) = word.split_once(':')?;
    let part = |digits: &str, most: i64| {
        let is_short = (1..=2).contains(&digits.len());
        let number: i64 = digits.parse().ok().filter(|_| is_short)?;
        (0..=most).contains(&number).then_some(number)
    };
    let minutes = part(hour, 23)? * 60 + part(minute, 59).filter(|_| minute.len() == 2)?;
    Some((TIMES + minutes, String::new()))
}

/// The value in thousandths and the unit that is grown together with it.
/// Nothing for a date, a time, an address or a reference.
fn value(word: &str) -> Option<(i64, String)> {
    let is_around = |sign: char| "()[]\";!?~+".contains(sign) || is_money(sign);
    let word = word.trim_matches(is_around);
    let (sign, word) = match word.strip_prefix(['-', '−', '–']) {
        Some(rest) => (-1, rest),
        None => (1, word),
    };
    let word = word.trim_start_matches(is_money);
    let is_number = |sign: char| {
        sign.is_ascii_digit() || ".,'\u{202f}".contains(sign) || sign == BETWEEN_GROUPS
    };
    let end = word.find(|sign| !is_number(sign)).unwrap_or(word.len());
    let (number, unit) = word.split_at(end);
    let is_unit = |sign: char| sign.is_alphabetic() || "%°.,:".contains(sign) || is_money(sign);
    if !unit.chars().all(is_unit) || !number.starts_with(|sign: char| sign.is_ascii_digit()) {
        return None;
    }
    let number = number.trim_end_matches(|sign: char| !sign.is_ascii_digit());
    let parts: Vec<&str> = number.split(|sign: char| !sign.is_ascii_digit()).collect();
    let digits: usize = parts.iter().map(|part| part.len()).sum();
    let (last, whole) = parts.split_last()?;
    let are_groups = whole.iter().skip(1).all(|part| part.len() == GROUP);
    if digits > MOST_DIGITS || !are_groups {
        return None;
    }
    let is_grouped =
        !whole.is_empty() && last.len() == GROUP && whole[0].len() <= GROUP && whole[0] != "0";
    // "11.12.2026" has groups of no usual length.
    if !is_grouped && whole.len() > 1 && last.len() > 2 {
        return None;
    }
    let (whole, decimals) = if is_grouped || whole.is_empty() {
        (parts.concat(), String::new())
    } else {
        (whole.concat(), last.chars().take(DECIMALS).collect())
    };
    let thousandths: i64 = format!("{whole}{decimals:0<DECIMALS$}").parse().ok()?;
    Some((sign * thousandths, name(unit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(line: &str) -> Vec<i64> {
        let found = of_line(line).into_iter();
        found.map(|(figure, ..)| figure.value).collect()
    }

    fn places(line: &str) -> Vec<u32> {
        let found = of_line(line).into_iter();
        found.map(|(figure, ..)| figure.place).collect()
    }

    #[test]
    fn reads_amounts_and_leaves_dates_and_references_out() {
        for (line, expected) in [
            ("Stored: 212.4 GB", vec![212_400]),
            ("Saldo: -1.980,12 €", vec![-1_980_120]),
            ("Files: 1 962 changed", vec![1_962_000]),
            ("Kwota: 4 890,00 PLN", vec![4_890_000]),
            ("Disk: 199GB (75%)", vec![199_000, 75_000]),
            ("Bezahlt: 640,00 ₴", vec![640_000]),
            ("Stored: 1950 GB", vec![1_950_000]),
            ("Files: 2031", vec![2_031_000]),
            ("Total: $2050", vec![2_050_000]),
            ("Freezer: –18 °C", vec![-18_000]),
            ("Departure 08:52", vec![TIMES + 532]),
            ("From 11.12.2026, 192.0.2.7", vec![]),
            ("Since 1950 we have baked bread", vec![]),
            ("Ke dni 1. 12. 2026: 140 kWh", vec![140_000]),
            ("© 2026 EUR Ltd", vec![]),
            ("Ticket #826 of 2026-11-12, BX-7215", vec![]),
            ("© 2026 Tide Ltd", vec![]),
        ] {
            assert_eq!(values(line), expected, "{line}");
        }
    }

    /// The name of a payee must not hide the amount beside it.
    #[test]
    fn a_place_is_named_by_the_words_beside_it() {
        assert_eq!(places("Größe: 41 GB"), places("Größe: 0 GB"));
        assert_ne!(places("Größe: 41 GB"), places("Fehler: 41"));
        assert_eq!(places("Total: EUR 41 Lipa"), places("Total: 900 EUR"));
        assert_eq!(
            places("Paid 210 Kč to Lipa, balance 9 100 Kč"),
            places("Paid 184 000 Kč to Market One Ltd, balance 212 Kč"),
        );
    }
}
