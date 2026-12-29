//! Whether a sentence speaks to whoever reads it.

use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

use super::context::Context;
use crate::{
    domain::demand::plain,
    model::{facts::MailKind, look::Look},
};

/// `words/reader.toml`.
static WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let lists: BTreeMap<String, Vec<String>> =
        toml::from_str(include_str!("../../../words/reader.toml"))
            .expect("the word lists are part of the program");
    let words = lists.into_values().flatten();
    words.map(|word| plain(&word)).collect()
});

/// News in the frame of a newsletter that is meant for the reader: "your garden
/// plot goes to another family", between the fox and the baker. An offer speaks
/// to the reader in every line, and there it means nothing.
pub(super) fn is_told_in_newsletter(context: &Context, look: Look) -> bool {
    let is_offer = matches!(context.facts.kind, MailKind::Advert | MailKind::Social);
    context.known_pattern.is_some() && !is_offer && speaks_to(&context.quote(look.source))
}

fn speaks_to(sentence: &str) -> bool {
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
