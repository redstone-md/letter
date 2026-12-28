//! Words that say how something ended, grown together with what may change:
//! "step-2-failed", "3failed", "backup.failed".

use crate::domain::sentences::tells_outcome;

/// Shorter runs of letters are chance in an id, unless they stand alone.
const LONG: usize = 4;
/// The end of many hosts, and no word about a state there.
const HOST_ENDS: [&str; 1] = ["online"];

/// The words of a host, an id or a number with letters that must not be
/// hidden, joined by a dash. Empty for nearly all of them.
pub(super) fn words(token: &str) -> String {
    let end = token.rsplit_once('.').map(|(_, end)| end);
    let end = end.filter(|end| end.len() == 2 || HOST_ENDS.contains(end));
    let read = end.map_or(token, |end| &token[..token.len() - end.len()]);
    let mut found = Vec::new();
    for piece in read.split(['-', '_', '.', ':', '/', ',']) {
        for run in piece.split(|sign: char| !sign.is_alphabetic()) {
            let is_word = !run.is_empty() && (run.len() == piece.len() || run.len() >= LONG);
            if is_word && tells_outcome(run) {
                found.push(run);
            }
        }
    }
    found.join("-")
}
