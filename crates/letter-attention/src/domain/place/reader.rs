//! Whether a sentence speaks to whoever reads it.

use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

use crate::domain::demand::plain;

/// `words/reader.toml`.
static WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let lists: BTreeMap<String, Vec<String>> =
        toml::from_str(include_str!("../../../words/reader.toml"))
            .expect("the word lists are part of the program");
    let words = lists.into_values().flatten();
    words.map(|word| plain(&word)).collect()
});

/// Whether a word of it means whoever reads it.
pub(crate) fn speaks_to(sentence: &str) -> bool {
    let mut words = sentence.split(|sign: char| !sign.is_alphanumeric());
    words.any(|word| is_you(&plain(word)))
}

/// Whether a word without capitals and accents means whoever reads it.
pub(crate) fn is_you(plain: &str) -> bool {
    WORDS.contains(plain)
}

/// Builds the list before the first mail waits for it.
pub(crate) fn prepare() {
    LazyLock::force(&WORDS);
}
