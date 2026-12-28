//! A masked text cut into its smallest pieces of meaning.
//!
//! "Payer: Jana Malá Amount: # EUR" is one sentence for a reader of sentences,
//! because the lines of a notice are joined. Cut at its labels it is four
//! units, and only one of them changes from mail to mail.

use super::says_something;

/// "a:" may be anything, "St:" is a label.
const SHORTEST_LABEL: usize = 2;

pub(super) fn units(sentence: &str) -> Vec<String> {
    let mut units: Vec<String> = Vec::new();
    let mut open: Vec<&str> = Vec::new();
    for word in sentence.split_whitespace() {
        if is_label(word) {
            close(&mut open, &mut units);
            units.push(word.to_owned());
        } else {
            open.push(word);
        }
    }
    close(&mut open, &mut units);
    units
}

fn close(open: &mut Vec<&str>, units: &mut Vec<String>) {
    if open.iter().any(|word| says_something(word)) {
        units.push(open.join(" "));
    }
    open.clear();
}

/// The last word of a label with its colon: "Payer:", "ordered(a):".
pub(crate) fn is_label(unit: &str) -> bool {
    unit.strip_suffix(':').is_some_and(|name| {
        name.chars().count() >= SHORTEST_LABEL
            && name.starts_with(char::is_alphabetic)
            && !name.contains(char::is_whitespace)
    })
}
