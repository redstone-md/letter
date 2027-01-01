//! Where a word, a number, a link or an address ends.

use crate::domain::demand::fold::{is_apostrophe, is_dropped, plain};

/// How far a word is followed to see whether it is an address.
const MAX_ADDRESS: usize = 320;
/// A line shorter than this was ended by its writer, not by wrapping.
const WRAPPED: usize = 45;

/// Knows the full stops that end no sentence. Words are asked in the spelling
/// of `plain`.
pub trait FullStops {
    fn is_abbreviation(&self, word: &str) -> bool;

    /// Whether this is a month in a language that gives it a capital, so that
    /// "5. Januar" is one date.
    fn is_capital_month(&self, word: &str) -> bool;
}

pub(super) fn is_link(text: &str) -> bool {
    ["http://", "https://", "www.", "ftp://", "mailto:"]
        .iter()
        .any(|start| {
            text.get(..start.len())
                .is_some_and(|found| found.eq_ignore_ascii_case(start))
        })
}

/// The end of the link or mail address that begins at `at`.
pub(super) fn address_end(piece: &str, at: usize) -> Option<usize> {
    let rest = &piece[at..];
    let is_end = |sign: char| sign.is_whitespace() || "<>\"«»".contains(sign);
    let trim = |found: &str| {
        found
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '\''])
            .len()
    };
    if is_link(rest) {
        let length = rest.find(is_end).unwrap_or(rest.len());
        return Some(at + trim(&rest[..length]).max(1));
    }
    if !rest.starts_with(char::is_alphanumeric) {
        return None;
    }
    let length = rest
        .char_indices()
        .take(MAX_ADDRESS)
        .find(|(_, sign)| is_end(*sign) || "(),;:".contains(*sign))
        .map_or_else(|| rest.len().min(MAX_ADDRESS), |(index, _)| index);
    let found = rest.get(..length)?;
    let (name, host) = found.split_once('@')?;
    let is_mail = !name.is_empty() && host.starts_with(char::is_alphanumeric);
    is_mail.then(|| at + trim(found))
}

/// Numbers keep the signs inside them ("15.1.2027", "10:30"); a number and
/// the letters after it are two words ("24h").
pub(super) fn word_end(piece: &str, at: usize) -> usize {
    let rest = &piece[at..];
    let is_number = rest.starts_with(|sign: char| sign.is_ascii_digit());
    let mut signs = rest.char_indices().peekable();
    let mut end = 0;
    while let Some((index, sign)) = signs.next() {
        let next = signs.peek().map(|(_, sign)| *sign);
        let belongs = if is_number {
            sign.is_ascii_digit()
                || ".:/-".contains(sign) && next.is_some_and(|next| next.is_ascii_digit())
        } else {
            sign.is_alphanumeric()
                || is_dropped(sign)
                || is_apostrophe(sign) && next.is_some_and(char::is_alphabetic)
                // The Catalan "l·l".
                || sign == '·' && rest[..index].ends_with(['l', 'L']) && matches!(next, Some('l' | 'L'))
                || sign == '.' && next.is_some_and(|next| next.is_lowercase() || next.is_numeric())
        };
        if !belongs {
            break;
        }
        end = index + sign.len_utf8();
    }
    at + end.max(1)
}

/// "14.12.", as a date without a year ends.
pub(super) fn is_day_and_month(word: &str) -> bool {
    let is_short = |part: &str| (1..=2).contains(&part.len());
    let is_number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let mut parts = word.split('.');
    let mut next = || {
        parts
            .next()
            .is_some_and(|part| is_short(part) && is_number(part))
    };
    next() && next() && parts.next().is_none()
}

pub(super) fn is_greek(sign: char) -> bool {
    matches!(sign, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}')
}

pub(super) fn joins(before: Option<char>, after: Option<char>) -> bool {
    let is_word = |sign: Option<char>| sign.is_some_and(char::is_alphanumeric);
    is_word(before) && is_word(after)
}

fn line_before(piece: &str, at: usize) -> &str {
    let start = piece[..at].rfind('\n').map_or(0, |found| found + 1);
    piece[start..at].trim()
}

/// Whether no wrapping ended the line before the break at `at`.
pub(super) fn is_short_line(piece: &str, at: usize) -> bool {
    line_before(piece, at).chars().count() < WRAPPED
}

/// Whether the writer ended the line before the break at `at`.
pub(super) fn line_ended(piece: &str, at: usize, next: &str) -> bool {
    let line = line_before(piece, at);
    let Some(first) = next.chars().next() else {
        return true;
    };
    let is_short = is_short_line(piece, at) && !first.is_lowercase();
    is_short || line.ends_with(':') || !first.is_alphanumeric() && !"([\"'«„“*".contains(first)
}

/// "5. Januar": some languages write the month with a capital.
pub(super) fn begins_with_month(text: &str, stops: &dyn FullStops) -> bool {
    let text = text.trim_start();
    let end = text.find(|sign: char| !sign.is_alphabetic());
    stops.is_capital_month(&plain(&text[..end.unwrap_or(text.len())]))
}

/// Whether the word that begins here goes on after a hyphen: "birch-shop".
pub(super) fn is_tied(piece: &str, at: usize) -> bool {
    let before = piece[..at].strip_suffix(['-', '_']);
    before.is_some_and(|before| before.ends_with(char::is_alphanumeric))
}
