//! Finds the numbers that are values, and times of the day. Dates, addresses,
//! years and references are none and are left out by their form.

use letter_core::{Alternative, SectionKind, SourceRange};

use super::{
    lines::Lines,
    units::{is_currency, is_money},
};
use crate::model::figure::FoundFigure;

/// Of a long text only the beginning is searched.
const MAX_BYTES: usize = 32 * 1024;
const MOST: usize = 40;
/// Longer numbers are references.
const MOST_DIGITS: usize = 9;
const GROUP: usize = 3;
const DECIMALS: usize = 3;
/// Keeps "1 962" from looking like a year.
pub(super) const BETWEEN_GROUPS: char = '\u{a0}';
/// A time of the day is so much more than its minutes. No other value is.
pub(super) const TIMES: i64 = 1_000_000_000_000;
/// The values of the new text of a mail.
pub(crate) fn figures(part: &Alternative) -> Vec<FoundFigure> {
    read(part).0
}

/// Whether the new text has a number that is neither a value nor written like a
/// date, an address or a reference, or more of them than are read.
pub(crate) fn has_unread(part: &Alternative) -> bool {
    read(part).1
}

fn read(part: &Alternative) -> (Vec<FoundFigure>, bool) {
    let mut left = MAX_BYTES;
    let mut found = Vec::new();
    let mut has_unread = false;
    for (offset, whole) in part.pieces(SectionKind::Newest) {
        let piece = super::super::mask::within(whole, left);
        left -= piece.len();
        has_unread |= piece.len() < whole.len();
        let mut at = offset;
        let mut lines = Lines::default();
        for line in piece.split_inclusive('\n') {
            for (figure, start, end) in lines.read(line) {
                if found.len() == MOST {
                    return (found, true);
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
        has_unread |= lines.has_unread;
    }
    (found, has_unread)
}

/// Whether the words of a figure say that it is money.
pub(super) fn is_amount(quote: &str) -> bool {
    quote.contains(is_money) || quote.split_whitespace().any(is_currency)
}

/// The letters of a word, for "GB)" and "GB," are one unit.
pub(super) fn name(word: &str) -> String {
    let letters = word
        .chars()
        .filter(|sign| sign.is_alphabetic() || *sign == '%');
    letters.flat_map(char::to_lowercase).collect()
}

/// "1" of "1 962", which goes on in the next word.
pub(super) fn is_open_group(number: &str) -> bool {
    let digits = number.trim_start_matches(['-', '−', '(']);
    let mut groups = digits.split(BETWEEN_GROUPS);
    let is_first = |group: &str| (1..=GROUP).contains(&group.len()) && !group.starts_with('0');
    groups.next().is_some_and(is_first)
        && digits
            .chars()
            .all(|sign| sign.is_ascii_digit() || sign == BETWEEN_GROUPS)
}

/// "962" or "962,50".
pub(super) fn is_group(word: &str) -> bool {
    let digits = word.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &word[digits..];
    digits == GROUP && !rest.contains([':', '/', '-']) && !rest.starts_with(char::is_alphabetic)
}

/// "08:52" in minutes, above all values.
pub(super) fn time(word: &str) -> Option<(i64, String)> {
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
pub(super) fn value(word: &str) -> Option<(i64, String)> {
    let is_around = |sign: char| "()[]\";!?~+|=<>≤≥≈".contains(sign) || is_money(sign);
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
    let is_unit = |sign: char| sign.is_alphabetic() || "%°.,:/".contains(sign) || is_money(sign);
    if !unit.chars().all(is_unit) || !number.starts_with(|sign: char| sign.is_ascii_digit()) {
        return None;
    }
    let number = number.trim_end_matches(|sign: char| !sign.is_ascii_digit());
    let parts: Vec<&str> = number.split(|sign: char| !sign.is_ascii_digit()).collect();
    let digits: usize = parts.iter().map(|part| part.len()).sum();
    let (last, whole) = parts.split_last()?;
    let are_groups = whole.iter().skip(1).all(|part| part.len() == GROUP);
    let is_reference = parts[0].len() > 1 && parts[0].starts_with('0');
    if digits > MOST_DIGITS || !are_groups || is_reference {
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
