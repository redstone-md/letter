//! "Ticket #2026122810000417": the number that joins the mails of one case.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{
    lexicon::{Lexicon, Topic},
    tokens::Text,
};

/// What follows the word "ticket". The first group is what introduces a
/// number, the second the number.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^([\s(\[]{0,3}(?:(?:id|no|nr|n|č|number|номер)\b\.?|[.:#№°=-]|[\s(\[]){0,6})([a-z0-9][a-z0-9._/-]{1,39})",
    )
    .expect("a constant expression")
});
/// "[#417]" and "[ABUSE-417]" in a subject say the same without the word.
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[(#|[A-Za-z]{2,12}[-#])([0-9][A-Za-z0-9-]{2,24})\]")
        .expect("a constant expression")
});
/// A number of this length needs no "#" before it.
const LONG: usize = 5;
/// How many bytes after the label are looked at.
const REACH: usize = 80;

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
        if let Some(number) = NUMBER
            .captures(rest)
            .and_then(|found| accepted(&found, named))
        {
            found.push((number.0, end + number.1.start..end + number.1.end));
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

fn accepted(found: &Captures<'_>, is_named: bool) -> Option<(String, std::ops::Range<usize>)> {
    let (lead, number) = (found.get(1)?.as_str(), found.get(2)?);
    let value = number.as_str().trim_end_matches(['.', '/', '-', '_']);
    let digits = value.bytes().filter(u8::is_ascii_digit).count();
    let is_introduced = is_named || lead.contains(|sign: char| !" \t\r\n([".contains(sign));
    let is_date = value.split(['.', '/']).count() == 3 && value.len() <= 10;
    let is_number = digits >= LONG || (is_introduced && digits > 0 && value.len() >= 3);
    (is_number && !is_date).then(|| {
        let start = number.start();
        (value.to_owned(), start..start + value.len())
    })
}
