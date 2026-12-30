//! Words that lose their last letter before a vowel: "l'accès", "dell'account"
//! are two words, "don't" and "п'ять" are one.

use super::fold::is_apostrophe;

/// What may stand before the apostrophe, without accents: French, Italian,
/// Catalan, Luxembourgish, Maltese and Irish.
const SHORTENED: [&str; 40] = [
    "l", "d", "j", "m", "n", "s", "t", "c", "b", "qu", "lorsqu", "puisqu", "jusqu", "quoiqu",
    "dell", "all", "dall", "nell", "sull", "coll", "un", "nessun", "ciascun", "qualcun", "alcun",
    "quest", "quell", "sant", "bell", "tutt", "dev", "gl", "com", "dov", "cos", "anch", "senz",
    "mezz", "il", "fl",
];

/// The bytes of the first word with its apostrophe, when `word` is two.
pub fn first_end(word: &str) -> Option<usize> {
    let (at, sign) = word
        .char_indices()
        .find(|(_, sign)| !sign.is_ascii_alphabetic())?;
    let end = at + sign.len_utf8();
    let is_followed = word[end..].starts_with(char::is_alphabetic);
    let is_known = || {
        SHORTENED
            .iter()
            .any(|known| known.eq_ignore_ascii_case(&word[..at]))
    };
    // "l'" is short for "it is"; "d's" and "t's" are letters of a list.
    let is_letter = || word[end..].eq_ignore_ascii_case("s");
    (is_apostrophe(sign) && is_followed && !is_letter() && is_known()).then_some(end)
}

/// The words that `word` consists of.
pub fn parts(word: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(word).filter(|word| !word.is_empty());
    std::iter::from_fn(move || {
        let word = rest?;
        let (first, others) = match first_end(word) {
            Some(end) => (&word[..end], Some(&word[end..])),
            None => (word, None),
        };
        rest = others;
        Some(first)
    })
}
