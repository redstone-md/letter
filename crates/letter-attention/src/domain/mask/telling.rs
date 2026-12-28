//! Words grown together with what may change: "step-2-failed", "3failed",
//! "backup.failed".

use std::{collections::HashSet, sync::LazyLock};

use regex::Regex;

use super::{CHANGING, ZERO, calendar, link_domain};
use crate::domain::{organisation::registrable_or_self, sentences::tells_outcome};

/// Shorter runs of letters are chance in an id, unless they stand alone.
const LONG: usize = 4;
/// Hosts are written in Latin letters nearly always, so a run of others is a
/// word. Shorter ones are units and endings.
const LONG_ELSEWHERE: usize = 3;
/// The end of many hosts, and no word about a state there.
const HOST_ENDS: [&str; 1] = ["online"];
/// Ends of hosts that only one network knows, or that are only an example.
const PRIVATE_ENDS: [&str; 7] = [
    "local",
    "localdomain",
    "lan",
    "internal",
    "intranet",
    "corp",
    "example",
];

/// "0", "0.00", "0GB", "0/3", but not the end of "1 000".
static NOTHING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^0(?:[.,]0+)?(?:/\d+|\p{L}{1,3})?$").expect("constant pattern"));

/// What stands for a link, an address, a host, or a word with numbers in it.
/// `names` are the names of the user and of the user's servers.
pub(super) fn replacement(token: &str, names: &HashSet<String>) -> String {
    let is_link = ["http", "www."].iter().any(|start| {
        let beginning = token.get(..start.len());
        beginning.is_some_and(|it| it.eq_ignore_ascii_case(start))
    });
    if is_link && token.contains(['/', '.']) {
        return format!("<{}>", link_domain(token));
    }
    if let Some((_, domain)) = token.rsplit_once('@') {
        return format!("@<{}>", registrable_or_self(domain));
    }
    let has_digit = token.contains(char::is_numeric);
    if !has_digit && token.contains(':') {
        // "std::vec" is no address.
        return token.to_owned();
    }
    if is_words_with_dots(token) {
        return in_words(token, names);
    }
    let is_nothing = NOTHING.is_match(token);
    let sign = if is_nothing { ZERO } else { CHANGING };
    match words(token) {
        words if words.is_empty() => sign.to_string(),
        words => format!("{sign}-{words}"),
    }
}

/// "server.started" and "report-3.log": the last part is a word, and nobody can
/// register a domain below it.
fn is_words_with_dots(token: &str) -> bool {
    let Some((_, end)) = token.rsplit_once('.') else {
        return false;
    };
    let end = end.to_lowercase();
    end.len() > 1
        && end.chars().all(char::is_alphabetic)
        && !token.contains(['/', ':'])
        && !PRIVATE_ENDS.contains(&end.as_str())
        && !psl::suffix(end.as_bytes()).is_some_and(|suffix| suffix.is_known())
}

/// The words as they are, and a sign for each part with a number or a name.
fn in_words(token: &str, names: &HashSet<String>) -> String {
    let mut masked = String::with_capacity(token.len());
    for piece in token.split_inclusive(['.', '-', '_']) {
        let word = piece.trim_end_matches(['.', '-', '_']);
        if word.contains(char::is_numeric) {
            masked.push(CHANGING);
            for telling in words(word).split('-').filter(|it| !it.is_empty()) {
                masked.push('-');
                masked.push_str(telling);
            }
        } else if names.contains(&word.to_lowercase()) {
            masked.push(CHANGING);
        } else {
            masked.push_str(word);
        }
        masked.push_str(&piece[word.len()..]);
    }
    masked
}

/// The words of a host, an id or a number with letters that must not be
/// hidden, joined by a dash. Empty for nearly all of them.
fn words(token: &str) -> String {
    let end = token.rsplit_once('.').map(|(_, end)| end);
    let end = end.filter(|end| end.len() == 2 || HOST_ENDS.contains(end));
    let read = end.map_or(token, |end| &token[..token.len() - end.len()]);
    let mut found = Vec::new();
    for piece in read.split(['-', '_', '.', ':', '/', ',']) {
        for run in piece.split(|sign: char| !sign.is_alphabetic()) {
            let is_word = !run.is_empty() && (run.len() == piece.len() || run.len() >= LONG);
            if (is_word && tells_outcome(run)) || is_foreign_word(run) {
                found.push(run);
            }
        }
    }
    found.join("-")
}

fn is_foreign_word(run: &str) -> bool {
    !run.is_ascii()
        && run.chars().count() >= LONG_ELSEWHERE
        && !calendar::is_of_time_or_size(&run.to_lowercase())
}
