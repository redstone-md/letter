//! Patterns from the words of the languages.

use std::collections::BTreeSet;

use crate::domain::{
    demand::{CodeWords, Packs},
    expression::Expression,
};

/// A pattern for the words that all languages have in one of their lists. A word
/// may hold a choice: "(confirm|verify) email".
pub(in crate::domain::place) fn any(of: fn(&CodeWords) -> &Vec<String>) -> String {
    let packs = Packs::shared();
    either(packs.heads().flat_map(|(_, head)| of(&head.code)))
}

/// The same for some words.
pub(super) fn either<'w>(words: impl IntoIterator<Item = &'w String>) -> String {
    let known: BTreeSet<&str> = words.into_iter().map(String::as_str).collect();
    // One "any ending" for all of them: each costs time when Letter starts.
    let begins = |word: &&str| word.ends_with('*');
    let (beginnings, whole): (Vec<&str>, Vec<&str>) = known.into_iter().partition(begins);
    let written = |words: Vec<&str>| {
        let words = words.iter().map(|word| word.trim_end_matches('*'));
        words.map(pattern_of).collect::<Vec<_>>().join("|")
    };
    match (beginnings.is_empty(), whole.is_empty()) {
        // An empty list must match nothing instead of everything.
        (true, true) => r"(?:[^\s\S])".to_owned(),
        (true, false) => format!("(?:{})", written(whole)),
        (false, true) => format!(r"(?:(?:{})\w*)", written(beginnings)),
        (false, false) => format!(r"(?:(?:{})\w*|{})", written(beginnings), written(whole)),
    }
}

fn pattern_of(word: &str) -> String {
    let word = regex::escape(word);
    let word = word.replace(r"\(", "(?:").replace(r"\)", ")");
    word.replace(r"\|", "|").replace(r"\*", r"\w*")
}

/// Every thread that judges mail keeps the states of each pattern, and these
/// have many. Beyond this size they are found anew.
const STATES: usize = 256 * 1024;

pub(in crate::domain::place) fn compile(pattern: &str) -> Expression {
    let pattern = format!("(?i){pattern}");
    Expression::with_room(&pattern, STATES).expect("constant pattern")
}

/// The words of one list, each as a word of its own.
pub(super) fn whole_words(pattern: &str) -> Expression {
    compile(&format!(r"\b{pattern}\b"))
}
