//! Whether a mail shows a picture that the approved text never had.
//!
//! A counting picture has another address in every mail, and the picture of a
//! new notice has another name. The mask keeps the words of an address and
//! drops what no person would write.

use std::{collections::BTreeMap, sync::LazyLock};

use super::{
    expression::Expression,
    mask::{link_domain, within},
};
use crate::model::text::TextPrint;

const MAX_ADDRESS: usize = 2_000;
/// Longer than any words that people write together in the name of a file.
const LONGEST_WORD: usize = 60;
/// "Strengths" has five consonants in a row, and an id has more.
const MOST_CONSONANTS: usize = 5;
/// Between the signs of a mixed id, words shorter than this are chance.
const SHORTEST_BESIDE_ID: usize = 5;
/// Letters up to "f" are part of a hexadecimal number in this company.
const HEXADECIMAL: &str = "abcdef";
/// "bad" is a word, and the groups of an id are longer.
const SHORTEST_GROUP: usize = 4;

/// Escaped signs come and go with the content of an id.
static ESCAPED: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"%[0-9A-Fa-f]{2}").expect("constant pattern"));
static WORD: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"[0-9A-Za-z]+").expect("constant pattern"));
/// The kind of a file is never a part of the id before it.
static KIND_OF_FILE: LazyLock<Expression> = LazyLock::new(|| {
    let kinds = "gif|png|jpe?g|webp|svg|bmp|php|aspx?|ashx|html?";
    Expression::new(&format!(r"(?i)\.(?:{kinds})[/?&;=]?$")).expect("constant pattern")
});
/// The parts of one id, with the signs that fill it up.
static NEIGHBOURS: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"#(?:[-_.~+=:]*#)*[+=~]*").expect("constant pattern"));

/// The address of a picture without ids and numbers.
pub(crate) fn mask(address: &str) -> String {
    let address = address.trim();
    if address.starts_with("cid:") {
        // Embedded pictures get a new name in every mail; the size of the file
        // tells them apart.
        return "cid".to_owned();
    }
    if address.starts_with("data:") {
        // The parser puts a digest in the place of the content.
        return within(address, MAX_ADDRESS).to_owned();
    }
    // "https://draw.example?text=pay" has words and no slash.
    let after_scheme = address.split_once("://").map_or("", |(_, rest)| rest);
    let host_end = after_scheme.find(['/', '?', '#']);
    let path = host_end.map_or("", |end| &after_scheme[end..]);
    let path = path.strip_prefix('/').unwrap_or(path);
    let path = ESCAPED.replace_all(within(path, MAX_ADDRESS), "+");
    let mut masked = String::with_capacity(path.len());
    for value in path.split_inclusive(['/', '?', '&', ';', '=']) {
        masked.push_str(&value_mask(value));
    }
    let masked = NEIGHBOURS.replace_all(&masked, "#");
    format!("{}/{}", link_domain(address), masked.to_lowercase())
}

fn value_mask(value: &str) -> String {
    let end = KIND_OF_FILE
        .find(value)
        .map_or(value.len(), |it| it.start());
    let (value, kind) = value.split_at(end);
    let is_hexadecimal = WORD.find_iter(value).any(|word| is_number(word.as_str()));
    let is_mixed = WORD.find_iter(value).any(|word| is_mixed(word.as_str()));
    let masked = WORD.replace_all(value, |word: &regex::Captures<'_>| {
        let word = &word[0];
        let is_part = is_hexadecimal
            && word.len() >= SHORTEST_GROUP
            && !word.eq_ignore_ascii_case("dead")
            && word
                .chars()
                .all(|sign| HEXADECIMAL.contains(sign.to_ascii_lowercase()));
        let is_chance = is_mixed && word.len() < SHORTEST_BESIDE_ID;
        if is_part || is_chance || !is_readable(word) {
            return "#".to_owned();
        }
        let letters = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
        let number = if letters.len() < word.len() { "#" } else { "" };
        format!("{letters}{number}")
    });
    masked.into_owned() + kind
}

/// Letters that people put together, with a number after them at most.
fn is_readable(word: &str) -> bool {
    let letters = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
    let is_plain = letters.chars().all(|sign| sign.is_ascii_alphabetic());
    if letters.is_empty() || !is_plain || letters.len() >= LONGEST_WORD {
        return false;
    }
    // "aB3" is no word, and "logo2" is one.
    let has_number = letters.len() < word.len();
    if has_number && letters.len() < 3 {
        return false;
    }
    has_usual_case(letters) && longest_consonants(letters) <= MOST_CONSONANTS
}

/// "logo", "LOGO", "trackingPixel", but not "QxZkPf".
fn has_usual_case(letters: &str) -> bool {
    if letters.chars().all(|sign| sign.is_ascii_uppercase()) {
        return true;
    }
    let humps = letters.split_inclusive(|sign: char| sign.is_ascii_uppercase());
    // Between two capitals stand at least two small letters.
    let mut middle = humps.skip(1).map(|piece| {
        piece
            .trim_end_matches(|sign: char| sign.is_ascii_uppercase())
            .len()
    });
    middle.all(|length| length >= 2)
}

fn longest_consonants(letters: &str) -> usize {
    letters
        .split(|sign: char| "aeiouyAEIOUY".contains(sign))
        .map(str::len)
        .max()
        .unwrap_or(0)
}

/// Capitals and small letters without any order, as in "QxZkPf3".
fn is_mixed(word: &str) -> bool {
    let has = |wanted: fn(&char) -> bool| word.chars().any(|sign| wanted(&sign));
    has(char::is_ascii_lowercase) && has(char::is_ascii_uppercase) && !is_readable(word)
}

fn is_number(word: &str) -> bool {
    word.contains(|sign: char| sign.is_ascii_digit())
        && word.chars().all(|sign| sign.is_ascii_hexdigit())
        && word.len() >= 4
}

/// How pictures stand in the name of a text: an embedded one is only counted.
pub(crate) fn names(pictures: &[(String, u32)]) -> Vec<String> {
    let mut names = BTreeMap::new();
    for (mask, count) in pictures {
        let is_data = mask.starts_with("data:");
        *names
            .entry(if is_data { "data" } else { mask })
            .or_insert(0_u32) += count;
    }
    names
        .into_iter()
        .map(|(mask, count)| format!("{count} {mask}"))
        .collect()
}

/// Everything the gate compares of the pictures. A picture that came with the
/// mail is known by its size, because its address says nothing.
pub(crate) fn shown(print: &TextPrint) -> Vec<(String, u32)> {
    let mut shown = print.pictures.clone();
    let sizes = print.picture_sizes.iter();
    shown.extend(sizes.map(|size| (format!("{size} bytes"), 1)));
    shown.sort_unstable();
    shown
}
