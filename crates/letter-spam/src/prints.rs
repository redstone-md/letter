//! What the mails of one campaign have in common, whatever address sends them.

use serde::{Deserialize, Serialize};

use crate::Verdict;

/// So many lessons are kept, the newest ones.
const MOST: usize = 500;
/// A shorter name is that of many.
const LETTERS_OF_A_NAME: usize = 8;
/// "Your order" is a subject of many.
const WORDS_OF_A_SUBJECT: usize = 3;

/// The name of the sender and the subject, folded. Empty where they are too
/// common to tell anything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Print {
    #[serde(default)]
    name: String,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    is_wanted: bool,
}

impl Print {
    pub fn of(name: &str, subject: &str) -> Self {
        let name = Some(folded(name)).filter(|it| letters(it) >= LETTERS_OF_A_NAME);
        let words = |it: &String| it.split(' ').filter(|word| letters(word) > 0).count();
        let subject = Some(folded(subject)).filter(|it| words(it) >= WORDS_OF_A_SUBJECT);
        Self {
            name: name.unwrap_or_default(),
            subject: subject.unwrap_or_default(),
            is_wanted: false,
        }
    }

    pub fn is_like(&self, other: &Self) -> bool {
        let is_same = |left: &str, right: &str| !left.is_empty() && left == right;
        is_same(&self.name, &other.name) || is_same(&self.subject, &other.subject)
    }
}

/// Whether the user called mail with this print spam. His last word counts.
pub(crate) fn are_against(marked: &[Print], print: &Print) -> bool {
    let last = marked.iter().rev().find(|it| it.is_like(print));
    last.is_some_and(|last| !last.is_wanted)
}

pub(crate) fn add(marked: &mut Vec<Print>, print: Print, verdict: Verdict) {
    let is_empty = print.name.is_empty() && print.subject.is_empty();
    // Wanted mail only has to be known beside a mark that it is like.
    let is_wanted = verdict == Verdict::Wanted;
    if is_empty || is_wanted && !marked.iter().any(|it| it.is_like(&print)) {
        return;
    }
    marked.push(with(print, verdict));
    let surplus = marked.len().saturating_sub(MOST);
    marked.drain(..surplus);
}

/// Takes back one `add` of the same mail.
pub(crate) fn remove(marked: &mut Vec<Print>, print: Print, verdict: Verdict) {
    let print = with(print, verdict);
    if let Some(at) = marked.iter().rposition(|it| *it == print) {
        marked.remove(at);
    }
}

fn with(print: Print, verdict: Verdict) -> Print {
    Print {
        is_wanted: verdict == Verdict::Wanted,
        ..print
    }
}

fn letters(text: &str) -> usize {
    text.chars().filter(|sign| sign.is_alphabetic()).count()
}

/// Lowercase words, every number the same: campaigns count their offers.
fn folded(text: &str) -> String {
    let words = text
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            if word.chars().all(char::is_numeric) {
                "0".to_owned()
            } else {
                word.to_lowercase()
            }
        });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_of_the_user_counts() {
        let mut marked = Vec::new();
        let first = Print::of("Solar Lamp Pro", "Now 40 % off");
        let next = Print::of("SOLAR  LAMP PRO", "Something else entirely");

        add(&mut marked, first.clone(), Verdict::Spam);
        assert!(are_against(&marked, &next));
        add(&mut marked, next.clone(), Verdict::Wanted);
        add(&mut marked, next.clone(), Verdict::Wanted);
        remove(&mut marked, next.clone(), Verdict::Wanted);
        assert!(!are_against(&marked, &first));
        remove(&mut marked, next.clone(), Verdict::Wanted);
        assert!(are_against(&marked, &next));
        remove(&mut marked, first, Verdict::Spam);
        assert!(marked.is_empty());
    }

    #[test]
    fn common_names_and_subjects_tell_nothing() {
        let mut marked = Vec::new();
        add(&mut marked, Print::of("Info", "Your order"), Verdict::Spam);
        assert!(marked.is_empty());

        let numbered = Print::of("", "Offer 17 ends in 3 days");
        assert!(numbered.is_like(&Print::of("", "Offer 18 ends in 2 days")));
        assert!(!numbered.is_like(&Print::of("", "Offer 18 begins in 2 days")));
    }
}
