//! Cuts a sentence into the pieces that the table knows.
//!
//! The training program outside this repository does the same.
//! Both must stay alike, and a test compares them.

use super::table::{Prefix, Row, Table};

/// More words than this in one sentence are a list or an attack.
const MOST_PIECES: usize = 80;
const LONGEST_PIECE: usize = 24;
/// Stands before the first piece of a word.
const START: char = '▁';

/// Calls `take` with the numbers of every piece.
pub fn each<'t>(sentence: &str, table: &'t Table, mut take: impl FnMut(Row<'t>)) {
    let mut left = MOST_PIECES;
    let mut found = |row: Option<Row<'t>>| {
        if let Some(row) = row.filter(|_| left > 0) {
            left -= 1;
            take(row);
        }
        left > 0
    };
    let mut chunks = sentence.split_whitespace();
    if chunks.clone().any(is_address) {
        found(table.sign("<link>"));
    }
    let mut number = String::new();
    while let Some(chunk) = chunks.next() {
        if is_address(chunk) {
            continue;
        }
        let mut rest = chunk;
        while let Some(sign) = rest.chars().next() {
            let end = if sign.is_ascii_digit() {
                let end = number_end(rest);
                number.push_str(&rest[..end]);
                // "48 200" is one number.
                let next = chunks.clone().next();
                let goes_on = end == rest.len()
                    && next
                        .is_some_and(|next| next.starts_with(|sign: char| sign.is_ascii_digit()));
                if !goes_on {
                    found(table.sign(kind_of(&number)));
                    number.clear();
                }
                end
            } else if sign.is_alphabetic() {
                let end = word_end(rest);
                if !word(&rest[..end], table, &mut found) {
                    return;
                }
                end
            } else {
                found(match sign {
                    '?' => table.sign("<?>"),
                    '!' => table.sign("<!>"),
                    '%' => table.sign("<%>"),
                    '€' | '$' | '£' => table.sign("<money>"),
                    _ => None,
                });
                sign.len_utf8()
            };
            rest = &rest[end..];
        }
    }
}

/// The longest known beginning, then the longest one of what is left. False
/// when there is no room for more.
fn word<'t>(word: &str, table: &'t Table, found: &mut impl FnMut(Option<Row<'t>>) -> bool) -> bool {
    let word: String = word
        .chars()
        .filter(|sign| !is_accent(*sign))
        .map(|sign| {
            if matches!(sign, '’' | 'ʼ') {
                '\''
            } else {
                sign
            }
        })
        .collect();
    let word = word.to_lowercase();
    let mut rest = word.as_str();
    let mut is_start = true;
    while !rest.is_empty() {
        let mut prefix = Prefix::default();
        let mut length = 0;
        if is_start {
            prefix.push(START);
            length = 1;
        }
        let mut longest = None;
        let mut prefixes = Vec::with_capacity(LONGEST_PIECE);
        for (at, sign) in rest.char_indices() {
            if length == LONGEST_PIECE {
                break;
            }
            length += 1;
            prefix.push(sign);
            prefixes.push((prefix, at + sign.len_utf8()));
        }
        for (prefix, end) in prefixes.into_iter().rev() {
            if let Some(row) = table.row(prefix) {
                longest = Some((row, end));
                break;
            }
        }
        let room = match longest {
            Some((row, end)) => {
                rest = &rest[end..];
                is_start = false;
                found(Some(row))
            }
            None if is_start => {
                is_start = false;
                true
            }
            None => {
                rest = &rest[rest.chars().next().map_or(0, char::len_utf8)..];
                found(table.sign("<unk>"))
            }
        };
        if !room {
            return false;
        }
    }
    true
}

fn is_address(chunk: &str) -> bool {
    chunk.contains("://")
        || chunk.starts_with("www.")
        || chunk.starts_with("mailto:")
        || chunk.trim_matches('@').contains('@')
}

/// Accents that are characters of their own; the table has none.
fn is_accent(sign: char) -> bool {
    matches!(sign, '\u{300}'..='\u{36f}' | '\u{ad}' | '\u{200b}'..='\u{200f}')
}

fn word_end(text: &str) -> usize {
    let mut signs = text.char_indices().peekable();
    while let Some((at, sign)) = signs.next() {
        let next = signs.peek().map(|(_, sign)| *sign);
        let joins = matches!(sign, '\'' | '’' | 'ʼ') && next.is_some_and(char::is_alphabetic);
        if !(sign.is_alphabetic() || is_accent(sign) || joins) {
            return at;
        }
    }
    text.len()
}

fn number_end(text: &str) -> usize {
    let mut signs = text.char_indices().peekable();
    while let Some((at, sign)) = signs.next() {
        let next = signs.peek().map(|(_, sign)| *sign);
        let joins = matches!(sign, '.' | ',' | ':' | '/' | '-')
            && next.is_some_and(|next| next.is_ascii_digit());
        if !(sign.is_ascii_digit() || joins) {
            return at;
        }
    }
    text.len()
}

fn kind_of(number: &str) -> &'static str {
    if number
        .chars()
        .all(|sign| matches!(sign, '0' | '.' | ',' | ':'))
    {
        return "<zero>";
    }
    let groups: Vec<&str> = number.split(['.', '/', ':', '-']).collect();
    let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
    let is_short = |length: &usize| *length <= 2;
    let is_plain = groups
        .iter()
        .all(|group| group.bytes().all(|sign| sign.is_ascii_digit()));
    let is_date = is_plain
        && match lengths.as_slice() {
            [_, minutes] if number.contains(':') => is_short(&lengths[0]) && *minutes == 2,
            [day, month] => is_short(day) && is_short(month) && !number.contains('-'),
            [year, month, day] if number.contains('-') => *year == 4 && *month == 2 && *day == 2,
            [day, month, year] => is_short(day) && is_short(month) && matches!(year, 2 | 4),
            _ => false,
        };
    if is_date { "<date>" } else { "<num>" }
}
