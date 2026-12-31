//! The signs and cells around a code that only its look needs.

use std::{borrow::Cow, sync::LazyLock};

use regex::Regex;

use super::{ANY_NAME, words::any};

/// What a page draws around or between the digits, and how it reads without.
static REPAIRS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    let copy = any(|words| &words.copy);
    let candidate =
        r"(?:[A-Z0-9]{1,3}-)?\d{3,8}(?:[ -]\d{2,4}){0,2}|[A-Z0-9]{3,8}(?:-[A-Z0-9]{3,5}){0,2}";
    [
        // A button "Copy" beside the code or above it.
        (format!(r"(?mi)^[^\S\n]*{copy}[^\S\n]*$"), ""),
        (format!(r"(?m)^[^\S\n]*({candidate})[^\S\n]+(?i:{copy})[^\S\n]*$"), "$1"),
        // "[482913]", "(482913)", "<482913>", "_482913_"
        (
            format!(r"(^|[\s\[(<{{'`_›])[\[(<{{'`_›][^\S\n]?({candidate})[^\S\n]?[\])>}}'`_‹]"),
            "$1 $2 ",
        ),
        // "| Code | 482913 |", "> 482913", "#482913" alone on their line
        (r"\|".to_owned(), " "),
        (
            format!(r"(?m)^[^\S\n]*[>#•]+[^\S\n]*({candidate})[^\S\n]*$"),
            "$1",
        ),
        // "482 – 913", and cells "482", "-", "913"
        (
            r"\b(\d{3})(?:[^\S\n]?[-–—][^\S\n]?|[^\S\n]*\n+[^\S\n]*[-–—][^\S\n]*\n+[^\S\n]*)(\d{3})\b".to_owned(),
            "$1-$2",
        ),
        (
            r"\b(\d{4})[^\S\n]?[-–—][^\S\n]?(\d{4})\b".to_owned(),
            "$1-$2",
        ),
        // "code = 482913", "code → 482913", "code (do not share): 482913"
        (r"[^\S\n][=→⇒➜➔][^\S\n]".to_owned(), ": "),
        (r"(?:…|\.{3})[….\s]*(\d)".to_owned(), ": $1"),
        (r"[^\S\n]\([^()\d\n]{1,40}\)[^\S\n]?:".to_owned(), ":"),
        // "482913.Do not share it"
        (r"(\d{4})\.(\p{Lu}\p{Ll})".to_owned(), "$1. $2"),
        (r"(\d{4})-(\p{Ll}{2})".to_owned(), "$1 - $2"),
    ]
    .into_iter()
    .map(|(pattern, instead)| (Regex::new(&pattern).expect("constant pattern"), instead))
    .collect()
});

/// The text as a reader sees it, or nothing when it names no code at all, as most
/// mail does. The repairs and the search behind them are slow.
pub(super) fn tidied(text: &str) -> Option<String> {
    let has_signs = text
        .bytes()
        .any(|sign| sign.is_ascii_digit() || sign.is_ascii_uppercase());
    if !has_signs || !ANY_NAME.is_match(text) {
        return None;
    }
    let signs = text.chars().filter(|sign| !is_invisible(*sign));
    let signs = signs.map(|sign| match sign {
        '\u{2010}' | '\u{2011}' => '-',
        '‘' | '’' | 'ʼ' => '\'',
        '\t' | '\r' => ' ',
        _ => sign,
    });
    let mut tidy = join_cells(&signs.collect::<String>());
    for (pattern, instead) in REPAIRS.iter() {
        if let Cow::Owned(better) = pattern.replace_all(&tidy, *instead) {
            tidy = better;
        }
    }
    Some(tidy)
}

/// Zero-width spaces and joiners, marks of direction, the soft hyphen.
fn is_invisible(sign: char) -> bool {
    matches!(
        sign,
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'
    )
}

/// Signs of a code that stand in boxes of their own.
const BOXES: std::ops::RangeInclusive<usize> = 4..=10;

/// "4", "8", "2", "9" on a line each, or "K 7 R W 2" on one.
fn join_cells(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    let (mut signs, mut pending) = (String::new(), String::new());
    let mut close = |signs: &mut String, pending: &mut String| {
        if BOXES.contains(&signs.len()) {
            joined.push_str(signs);
            joined.push('\n');
        } else {
            joined.push_str(pending);
        }
        signs.clear();
        pending.clear();
    };
    for line in text.split_inclusive('\n') {
        let word = line.trim();
        if word.is_empty() && !signs.is_empty() {
            pending.push_str(line);
        } else if is_box(word) {
            signs.push_str(word);
            pending.push_str(line);
        } else {
            close(&mut signs, &mut pending);
            let is_row = word.contains(' ') && word.split(' ').all(is_box);
            if is_row && word.contains(|sign: char| sign.is_ascii_uppercase()) {
                signs.extend(word.split(' '));
                pending.push_str(line);
                close(&mut signs, &mut pending);
            } else {
                pending.push_str(line);
                close(&mut signs, &mut pending);
            }
        }
    }
    close(&mut signs, &mut pending);
    joined
}

fn is_box(word: &str) -> bool {
    let mut signs = word.bytes();
    signs
        .next()
        .is_some_and(|sign| sign.is_ascii_digit() || sign.is_ascii_uppercase())
        && signs.next().is_none()
}

pub(super) fn prepare() {
    LazyLock::force(&REPAIRS);
}
