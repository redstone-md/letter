//! Passwords and codes, which nobody can guess.

use super::{
    alphabet::small,
    scan::{chunks, is_sign},
};

/// What people write before one, in the languages whose words Letter puts back
/// and in English.
const LABELS: [&str; 14] = [
    "heslo", "hesla", "heslem", "hasło", "hasła", "hasłem", "jelszó", "jelszava", "parolă",
    "parola", "şifre", "password", "pin", "wifi",
];
/// A code has its name right before it: "kód", "kod", "cod", "code".
const CODES: [&str; 4] = ["kód", "kod", "cod", "code"];
/// Words between the label and what it is for: "heslo k wifi je".
const BETWEEN: usize = 4;

/// Whether the words at a place may be a secret. `before` is the text so far.
pub fn may_follow(before: &str) -> bool {
    let line = before.trim_end();
    let line = line.rsplit('\n').next().unwrap_or_default();
    // On the next line only after a colon.
    let is_next_line = before[before.trim_end().len()..].contains('\n');
    if is_next_line && !line.ends_with(':') {
        return false;
    }
    // The next sentence speaks of something else.
    let line = line.rsplit(". ").next().unwrap_or_default();
    let words: Vec<&str> = chunks(line).map(|chunk| chunk.text).collect();
    let mut nearest = words.iter().rev().take(BETWEEN);
    let is_code = nearest
        .clone()
        .next()
        .is_some_and(|word| is_one(word, &CODES));
    is_code || nearest.any(|word| is_one(word, &LABELS))
}

/// The label may have lost letters itself.
fn is_one(word: &str, labels: &[&str]) -> bool {
    let word = word.trim_matches(|sign: char| !sign.is_alphabetic() && !is_sign(sign));
    let length = word.chars().count();
    labels.iter().any(|label| {
        label.chars().count() == length
            && word
                .chars()
                .zip(label.chars())
                .all(|(sign, letter)| is_sign(sign) || small(sign) == letter)
    })
}
