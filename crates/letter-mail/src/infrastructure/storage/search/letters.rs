//! One spelling for the index and for queries.

use std::borrow::Cow;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The text in lowercase and without accents.
///
/// SQLite removes the accents of Latin letters only. Cyrillic mail writes е for
/// ё, and й or ї may arrive as one character or as two. Signs that nobody sees,
/// such as soft hyphens, must not divide a word, nor the apostrophe of
/// Ukrainian, which is typed in four ways or left out.
pub(super) fn fold(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
            Cow::Owned(text.to_ascii_lowercase())
        } else {
            Cow::Borrowed(text)
        };
    }
    let mut folded = String::with_capacity(text.len());
    let mut before = ' ';
    for sign in text.nfd() {
        match sign {
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' => continue,
            '\'' | '’' | '`' | '\u{2bc}' if is_cyrillic(before) => continue,
            // It counts as a letter, but only divides words elsewhere.
            '\u{2bc}' => folded.push('\''),
            _ if is_accent(sign) => continue,
            _ => folded.extend(sign.to_lowercase().map(plain)),
        }
        before = sign;
    }
    Cow::Owned(folded)
}

/// Marks of other scripts are vowels and stay.
fn is_accent(sign: char) -> bool {
    is_combining_mark(sign) && ('\u{300}'..='\u{36f}').contains(&sign)
}

fn is_cyrillic(sign: char) -> bool {
    ('\u{400}'..='\u{4ff}').contains(&sign)
}

/// Letters that have an accent of their own and no form without it.
fn plain(sign: char) -> char {
    match sign {
        'ґ' => 'г',
        'ł' => 'l',
        'ø' => 'o',
        'đ' => 'd',
        other => other,
    }
}

/// The words of a folded text, divided where the index divides them.
pub(super) fn words(folded: &str) -> impl Iterator<Item = &str> {
    folded
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
}
