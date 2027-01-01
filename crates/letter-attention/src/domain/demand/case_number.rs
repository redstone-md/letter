//! "Ticket #2026122810000417": the number that joins the mails of one case.

use std::sync::LazyLock;

use super::{fold::plain, lexicon::Lexicon, tokens::Text, topic::Topic};
use crate::domain::expression::Expression;

/// The number itself, behind the word "ticket" and what introduces it.
static NUMBER: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"(?i)^[a-z0-9][a-z0-9._/-]{1,39}").expect("a constant expression")
});
/// "[#417]" and "[ABUSE-417]" in a subject say the same without the word.
static BRACKETS: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"\[(#|[A-Za-z]{2,12}[-#])([0-9][A-Za-z0-9-]{2,24})\]")
        .expect("a constant expression")
});
/// A number of this length needs no "#" before it.
const LONG: usize = 5;
/// How many bytes after the label are looked at.
const REACH: usize = 80;
/// How many signs and words such as "no." may introduce a number.
const LEAD: usize = 9;
/// "º" is a letter to Unicode: "nº 4411".
const SIGNS: &str = "([.:#№°º=-";

/// The numbers and their bytes in the source.
pub fn case_numbers(
    lexicon: &Lexicon,
    text: &Text,
    pieces: &[(usize, &str)],
    is_subject: bool,
) -> Vec<(String, std::ops::Range<usize>)> {
    let mut found = Vec::new();
    for label in lexicon.find(Topic::CaseLabel, text) {
        let end = text.source(label).end;
        let Some((offset, piece)) = pieces
            .iter()
            .find(|(offset, piece)| (*offset..=offset + piece.len()).contains(&end))
        else {
            continue;
        };
        let rest = &piece[end - offset..];
        let rest = &rest[..rest.floor_char_boundary(REACH.min(rest.len()))];
        let named =
            piece[text.source(label).start - offset..end - offset].contains(char::is_whitespace);
        let (lead, behind) = rest.split_at(lead(rest, lexicon));
        if let Some(number) = NUMBER.find(behind)
            && let Some(number) = accepted(lead, number.as_str(), named)
        {
            let start = end + lead.len();
            found.push((number.to_owned(), start..start + number.len()));
        }
    }
    if let Some((offset, subject)) = pieces.first().filter(|_| is_subject && found.is_empty()) {
        for number in BRACKETS
            .captures_iter(subject)
            .filter_map(|found| found.get(2))
        {
            found.push((
                number.as_str().to_owned(),
                offset + number.start()..offset + number.end(),
            ));
        }
    }
    found
}

/// The length of " no. #" and " číslo: " at the beginning of a text.
fn lead(text: &str, lexicon: &Lexicon) -> usize {
    let mut length = 0;
    for _ in 0..LEAD {
        let rest = &text[length..];
        let Some(sign) = rest.chars().next() else {
            break;
        };
        if sign.is_whitespace() || SIGNS.contains(sign) {
            length += sign.len_utf8();
            continue;
        }
        let word = rest.find(|sign: char| !sign.is_alphanumeric() || SIGNS.contains(sign));
        let word = &rest[..word.unwrap_or(rest.len())];
        if word.is_empty() || !lexicon.vocabulary.numbering.has(&plain(word)) {
            break;
        }
        length += word.len();
    }
    length
}

fn accepted<'a>(lead: &str, number: &'a str, is_named: bool) -> Option<&'a str> {
    let value = number.trim_end_matches(['.', '/', '-', '_']);
    let digits = value.bytes().filter(u8::is_ascii_digit).count();
    let is_introduced = is_named || lead.contains(|sign: char| !" \t\r\n([".contains(sign));
    let is_date = value.split(['.', '/']).count() == 3 && value.len() <= 10;
    let is_number = digits >= LONG || (is_introduced && digits > 0 && value.len() >= 3);
    (is_number && !is_date).then_some(value)
}
