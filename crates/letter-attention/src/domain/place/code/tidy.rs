//! The signs and cells around a code that only its look needs.

use std::{borrow::Cow, sync::LazyLock};

use super::{typed, words::any};
use crate::domain::{
    expression::Expression,
    wording::{List, Words},
};

/// What a page draws around or between the digits.
struct Repair {
    /// A cheap look at the text, as hardly a mail needs any of them.
    may_help: fn(&str) -> bool,
    pattern: Expression,
    /// How it reads without.
    instead: &'static str,
}

impl Repair {
    fn new(may_help: fn(&str) -> bool, pattern: &str, instead: &'static str) -> Self {
        let pattern = Expression::new(pattern).expect("constant pattern");
        Self {
            may_help,
            pattern,
            instead,
        }
    }
}

const CANDIDATE: &str =
    r"(?:[A-Z0-9]{1,3}-)?\d{3,8}(?:[ -]\d{2,4}){0,2}|[A-Z0-9]{3,8}(?:-[A-Z0-9]{3,5}){0,2}";

static COPYING: LazyLock<Words> = LazyLock::new(|| Words::of([List::Copy]));

/// For a text that speaks of copying: a button "Copy" above the code or beside it.
static BUTTONS: LazyLock<[Repair; 2]> = LazyLock::new(|| {
    let copy = any(|words| &words.copy);
    let alone = format!(r"(?m)^[^\S\n]*(?i:{copy})[^\S\n]*$");
    let beside = format!(r"(?m)^[^\S\n]*({CANDIDATE})[^\S\n]+(?i:{copy})[^\S\n]*$");
    [
        Repair::new(|_| true, &alone, ""),
        Repair::new(|_| true, &beside, "$1"),
    ]
});

static REPAIRS: LazyLock<[Repair; 10]> = LazyLock::new(|| {
    let boxed = format!(r"(^|[\s\[(<{{'`_›])[\[(<{{'`_›][^\S\n]?({CANDIDATE})[^\S\n]?[\])>}}'`_‹]");
    let marked = format!(r"(?m)^[^\S\n]*[>#•]+[^\S\n]*({CANDIDATE})[^\S\n]*$");
    let split = concat!(
        r"\b(\d{3})(?:[^\S\n]?[-–—][^\S\n]?",
        r"|[^\S\n]*\n+[^\S\n]*[-–—][^\S\n]*\n+[^\S\n]*)(\d{3})\b"
    );
    let has_opening = |text: &str| {
        let signs = ['[', '(', '<', '{', '\'', '`', '_', '›'];
        stand_between(text, &signs, |_| true, begins_code)
    };
    let has_mark = |text: &str| stand_between(text, &['>', '#', '•'], |_| true, begins_code);
    let has_dash =
        |text: &str| stand_between(text, &['-', '–', '—'], char::is_numeric, char::is_numeric);
    let has_remark = |text: &str| stand_between(text, &[')'], |_| true, |sign| sign == ':');
    let has_point = |text: &str| stand_between(text, &['.'], char::is_numeric, char::is_alphabetic);
    let has_hyphen =
        |text: &str| stand_between(text, &['-'], char::is_numeric, char::is_alphabetic);
    [
        // "[482913]", "(482913)", "<482913>", "_482913_"
        Repair::new(has_opening, &boxed, "$1 $2 "),
        // "| Code | 482913 |", "> 482913", "#482913" alone on their line
        Repair::new(|text| text.contains('|'), r"\|", " "),
        Repair::new(has_mark, &marked, "$1"),
        // "482 – 913", and cells "482", "-", "913"
        Repair::new(has_dash, split, "$1-$2"),
        Repair::new(
            has_dash,
            r"\b(\d{4})[^\S\n]?[-–—][^\S\n]?(\d{4})\b",
            "$1-$2",
        ),
        // "code = 482913", "code → 482913", "code (do not share): 482913"
        Repair::new(
            |text| text.contains(['=', '→', '⇒', '➜', '➔']),
            r"[^\S\n][=→⇒➜➔][^\S\n]",
            ": ",
        ),
        Repair::new(
            |text| text.contains('…') || text.contains("..."),
            r"(?:…|\.{3})[….\s]*(\d)",
            ": $1",
        ),
        Repair::new(has_remark, r"[^\S\n]\([^()\d\n]{1,40}\)[^\S\n]?:", ":"),
        // "482913.Do not share it"
        Repair::new(has_point, r"(\d{4})\.(\p{Lu}\p{Ll})", "$1. $2"),
        Repair::new(has_hyphen, r"(\d{4})-(\p{Ll}{2})", "$1 - $2"),
    ]
});

/// Whether one of the signs stands between two such others, spaces and empty
/// lines left out. Spaces belong to one sign on each side, so this takes no
/// longer than the text.
fn stand_between(
    text: &str,
    signs: &[char],
    before: fn(char) -> bool,
    behind: fn(char) -> bool,
) -> bool {
    text.match_indices(signs).any(|(at, sign)| {
        let rest = &text[at + sign.len()..];
        rest.trim_start().starts_with(behind)
            && text[..at].trim_end().chars().next_back().is_none_or(before)
    })
}

fn begins_code(sign: char) -> bool {
    sign.is_ascii_uppercase() || sign.is_numeric()
}

/// The name of a code. A text without one brings none, as most mail does.
static NAMES: LazyLock<Words> = LazyLock::new(|| Words::of([List::Code, List::Whole, List::Pin]));

/// The text as a reader sees it, or nothing when it names no code and asks to type
/// nothing. This is asked of every mail, so it is the first look and a cheap one.
pub(super) fn tidied(text: &str) -> Option<String> {
    let has_signs = text
        .bytes()
        .any(|sign| sign.is_ascii_digit() || sign.is_ascii_uppercase());
    if !has_signs || !(NAMES.stand_in(text) || typed::may_stand_in(text)) {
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
    let buttons = COPYING.stand_in(&tidy).then(|| BUTTONS.iter());
    for repair in buttons.into_iter().flatten().chain(REPAIRS.iter()) {
        if !(repair.may_help)(&tidy) {
            continue;
        }
        if let Cow::Owned(better) = repair.pattern.replace_all(&tidy, repair.instead) {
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
    LazyLock::force(&BUTTONS);
    LazyLock::force(&REPAIRS);
    for words in [&NAMES, &COPYING] {
        LazyLock::force(words);
    }
}
