//! The words of a title that name something.

use std::sync::LazyLock;

use super::{
    Things, joined,
    names::{self, trimmed},
};
use crate::domain::{
    demand::Text,
    expression::Expression,
    pairs::{is_in_subject, sentence::Said, words::StateWords},
};

/// A longer one is an id, which every notice has anew.
const LONGEST_NUMBER: usize = 6;
/// Numbers and versions, which every notice has anew.
static NUMBER: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"^(?:v?\d|[#№$€])").expect("constant pattern"));
static COMMIT: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"^[0-9a-f]*\d[0-9a-f]*$").expect("constant pattern"));
static COUNT: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"^([a-z]+):\d+$").expect("constant pattern"));
const SHORTEST_COMMIT: usize = 7;

impl Things<'_> {
    /// The words of the subject that name something.
    pub(super) fn title(&self) -> String {
        joined(self.tellings().into_iter().map(|(_, word)| word))
    }

    /// The words of the title that name something, each with its place. A number
    /// belongs to the word before it: "Rack 3", but not "Build 42".
    fn tellings(&self) -> Vec<(usize, String)> {
        let subject = self.content.subject.as_str();
        let mut found: Vec<(usize, String)> = Vec::new();
        let mut is_after_name = false;
        let mut end = 0;
        for piece in subject.split_whitespace() {
            let start = end + subject[end..].find(piece).unwrap_or_default();
            end = start + piece.len();
            let bare = trimmed(piece);
            if is_after_name && !piece.starts_with('#') && is_short_number(bare) {
                if let Some((_, word)) = found.last_mut() {
                    word.push(' ');
                    word.push_str(bare);
                }
                is_after_name = false;
                continue;
            }
            let word = self.telling(piece);
            is_after_name = word.is_some();
            let place = start + piece.find(bare).unwrap_or_default();
            found.extend(word.map(|word| (place, word)));
        }
        found
    }

    /// The words of the title that neither belong to the name nor say the
    /// state.
    pub(super) fn beside(&self, name: &str, saying: &[&Said]) -> Vec<String> {
        let says = |place: usize, word: &str| {
            let is_inside = |said: &&&Said| {
                is_in_subject(said.source) && (said.source.start..said.source.end).contains(&place)
            };
            saying.iter().any(|said| is_inside(&said)) && self.words.knows(word)
        };
        self.tellings()
            .into_iter()
            .filter(|(place, word)| !says(*place, word) && !name.contains(word.as_str()))
            .map(|(_, word)| word)
            .collect()
    }

    /// "Shop on web-1" and "web-1:80": what runs on the thing.
    pub(super) fn guests(&self, sentence: &str, name: &str) -> Vec<String> {
        let words: Vec<&str> = sentence.split_whitespace().collect();
        let guest = |three: &[&str]| {
            let host = trimmed(three[2]).to_lowercase();
            let is_guest = !host.is_empty()
                && name.contains(&host)
                && self.words.is(&self.words.target, trimmed(three[1]));
            is_guest.then(|| self.telling(three[0])).flatten()
        };
        let port = |word: &&str| {
            let word = trimmed(word).to_lowercase();
            let (host, port) = word.rsplit_once(':')?;
            let is_mine = is_short_number(port) && name.split([' ', '(', ')']).any(|it| it == host);
            is_mine.then_some(word)
        };
        let ports = words.iter().filter_map(port);
        words.windows(3).filter_map(guest).chain(ports).collect()
    }

    fn telling(&self, piece: &str) -> Option<String> {
        let inner = trimmed(piece).to_lowercase();
        // "[FIRING:2]"
        let inner = COUNT.replace_all(&inner, "$1").into_owned();
        if piece.starts_with('#') || inner.contains("://") || inner.contains('@') {
            return None;
        }
        if names::address(&inner).is_some() {
            return Some(inner);
        }
        let is_commit = inner.len() >= SHORTEST_COMMIT && COMMIT.is_match(&inner);
        if is_commit || NUMBER.is_match(&inner) {
            return None;
        }
        let mut read = Text::default();
        read.push(&inner, 0, StateWords::lexicon());
        let calendar = &StateWords::lexicon().vocabulary;
        let says_nothing = (0..read.tokens().len()).all(|at| {
            let word = read.word(at).unwrap_or_default();
            !word.contains(char::is_alphanumeric)
                || self.words.at(&self.words.filler, &read, at).is_some()
                || calendar.months.iter().any(|month| month.has(word))
                || calendar.weekdays.iter().any(|day| day.has(word))
        });
        (!says_nothing).then_some(inner)
    }
}

pub(super) fn is_short_number(word: &str) -> bool {
    (1..=LONGEST_NUMBER).contains(&word.len()) && word.bytes().all(|sign| sign.is_ascii_digit())
}
