//! Threats that are only repeated: "Fraudsters write: “Your account will be
//! closed today”".

use std::ops::Range;

/// Opening signs and those that close them. „…“ and “…” share a sign.
const PAIRS: [(char, &[char]); 4] = [
    ('«', &['»']),
    ('„', &['“', '”', '"']),
    ('“', &['”', '"']),
    ('"', &['"']),
];
/// A name or a state stands in quotation marks too: status "account locked".
const FEWEST_WORDS: usize = 4;

/// Whether the words stand inside a quoted sentence of their line.
pub(crate) fn is_cited(piece: &str, words: &Range<usize>) -> bool {
    let start = piece
        .get(..words.start)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |found| found + 1);
    let Some(line) = piece.get(start..).and_then(|rest| rest.lines().next()) else {
        return false;
    };
    let mut open: Option<(usize, &[char])> = None;
    for (index, sign) in line.char_indices() {
        let at = start + index;
        match open {
            Some((from, closing)) if closing.contains(&sign) => {
                if from <= words.start && words.end <= at {
                    let quoted = piece.get(from..at).unwrap_or_default();
                    return quoted.split_whitespace().count() >= FEWEST_WORDS;
                }
                open = None;
            }
            Some(_) => {}
            None if at >= words.end => return false,
            None => {
                let pair = PAIRS.iter().find(|(opening, _)| *opening == sign);
                open = pair.map(|(_, closing)| (at + sign.len_utf8(), *closing));
            }
        }
    }
    false
}
