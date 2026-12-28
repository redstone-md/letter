//! Letters that were pressed outside of a field, and when they are words.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

/// So many letters are words and not commands, within a moment or one after the
/// other at a steady pace.
pub const LETTERS: usize = 4;

/// `S` is how things stood before it.
pub struct Letter<S> {
    /// Or a sign between two words, which counts for no letter.
    pub text: String,
    pub at: Instant,
    /// Since the letter before.
    pub gap: Duration,
    /// It waited for the program, so its gap is only assumed.
    pub is_late: bool,
    pub before: S,
    pub is_written: bool,
}

pub fn letter<'a>(key: &str, text: Option<&'a str>) -> Option<&'a str> {
    let text = text.filter(|_| key.chars().count() == 1)?;
    text.chars().all(char::is_alphabetic).then_some(text)
}

/// A space, a digit or a mark. People write short words, and every one of them
/// alone would be a few commands.
pub fn sign<'a>(key: &str, text: Option<&'a str>) -> Option<&'a str> {
    if key == "space" {
        return Some(" ");
    }
    let text = text.filter(|_| key.chars().count() == 1)?;
    let is_sign = |sign: char| !sign.is_alphabetic() && !sign.is_control();
    (!text.is_empty() && text.chars().all(is_sign)).then_some(text)
}

fn is_letter<S>(letter: &&Letter<S>) -> bool {
    letter.text.chars().all(char::is_alphabetic)
}

pub fn is_word<S>(letters: &[Letter<S>], wanted: usize) -> bool {
    let letters = letters.iter().filter(is_letter);
    letters.clone().count() >= LETTERS && different(letters) >= wanted
}

pub fn different<'a, S: 'a>(letters: impl Iterator<Item = &'a Letter<S>>) -> usize {
    letters
        .filter(is_letter)
        .map(|letter| letter.text.as_str())
        .collect::<HashSet<_>>()
        .len()
}
