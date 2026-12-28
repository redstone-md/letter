//! Names that change from mail to mail: "Payment from Owen Clarke".
//!
//! A mask knows numbers and dates, but not that somebody new has paid. The
//! place of a name is known by three signs together: the subject and the text
//! show the same name, nothing else in the subject could be one, and earlier
//! confirmed mail with exactly the same other words showed many different ones.
//! A state such as "Corrupt" fails the last sign, a remark the first.
//!
//! This lowers nothing. It only keeps a decision about one name from holding
//! back the next name, which then goes the way of any undecided mail.

use std::collections::HashSet;

use letter_core::PortError;

use crate::{
    model::{evidence::Evidence, facts::Facts, text::TextPrint},
    ports::history::History,
};

/// Longer texts are no notices.
const MOST_BYTES: usize = 8 * 1024;
/// A longer row of capitals is a headline.
const MOST_WORDS: usize = 4;
/// "de", "van", "der" inside a name.
const LONGEST_PARTICLE: usize = 3;
/// So many names prove that the next one says nothing. States are fewer.
const ENOUGH_NAMES: usize = 8;
/// Earlier texts of the sender that are compared.
const MOST_TEXTS: usize = 200;

/// The one name that stands in the subject and again in the text.
pub(super) fn shared_name<'s>(subject: &'s str, text: &str) -> Option<&'s str> {
    if subject.len() + text.len() > MOST_BYTES {
        return None;
    }
    let mut shared = candidates(subject)
        .into_iter()
        .filter(|name| stands_in(name, text));
    shared.next().filter(|_| shared.next().is_none())
}

/// Rows of words that begin with a capital. Words in capitals alone are
/// currencies and states: "EUR", "FAILED".
fn candidates(subject: &str) -> Vec<&str> {
    let mut found = Vec::new();
    // Start and end of the row, its words, and the place behind particles.
    let mut row: Option<(usize, usize, usize)> = None;
    let close = |row: Option<(usize, usize, usize)>, found: &mut Vec<_>| {
        let short = row.filter(|(.., words)| *words <= MOST_WORDS);
        found.extend(short.map(|(start, end, _)| &subject[start..end]));
    };
    for piece in subject.split_inclusive(char::is_whitespace) {
        let offset = piece.as_ptr() as usize - subject.as_ptr() as usize;
        let word = piece.trim_matches(|sign: char| !sign.is_alphanumeric());
        let start = offset + piece.find(word).unwrap_or(0);
        let end = start + word.len();
        let is_particle = word.chars().count() <= LONGEST_PARTICLE
            && !word.is_empty()
            && word.chars().all(char::is_lowercase);
        if is_title(word) {
            row = Some(match row {
                Some((first, _, words)) => (first, end, words + 1),
                None => (start, end, 1),
            });
        } else if !is_particle {
            close(row.take(), &mut found);
        }
        if piece
            .trim_end()
            .ends_with([':', ',', '.', '!', '?', ';', ')'])
        {
            close(row.take(), &mut found);
        }
    }
    close(row, &mut found);
    found
}

fn is_title(word: &str) -> bool {
    word.starts_with(char::is_uppercase)
        && word.chars().any(char::is_lowercase)
        && !word.contains(char::is_numeric)
}

fn stands_in(name: &str, text: &str) -> bool {
    text.match_indices(name).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + name.len()..].chars().next();
        [before, after]
            .into_iter()
            .flatten()
            .all(|sign| !sign.is_alphanumeric())
    })
}

/// Whether every displayed text is a decided one with another name, in a place
/// where confirmed mail has shown many.
pub(crate) fn differ_only(
    evidence: &Evidence,
    facts: &Facts,
    decided: &[TextPrint],
    history: &dyn History,
) -> Result<bool, PortError> {
    let is_same = |one: &TextPrint, other: &TextPrint| {
        one.part == other.part && one.frame.is_some() && one.frame == other.frame
    };
    let is_whole = facts.prints.len() == decided.len()
        && facts
            .prints
            .iter()
            .all(|print| print.is_complete && decided.iter().any(|known| is_same(print, known)));
    if facts.prints.is_empty() || !is_whole {
        return Ok(false);
    }
    let texts = history.texts_of(&facts.sender.party, evidence.seen_from(), MOST_TEXTS)?;
    Ok(facts.prints.iter().all(|print| {
        let alike = texts.iter().filter(|text| is_same(print, &text.print));
        let names: HashSet<_> = alike.map(|text| &text.print.key).collect();
        names.len() >= ENOUGH_NAMES
    }))
}
