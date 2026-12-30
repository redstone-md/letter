//! One spelling for the index and for queries.

pub(super) use letter_core::fold;

/// The words of a folded text, divided where the index divides them.
pub(super) fn words(folded: &str) -> impl Iterator<Item = &str> {
    folded
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
}
