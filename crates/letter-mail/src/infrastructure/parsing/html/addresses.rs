//! Addresses inside styles, and the pictures that travel with a message.

use std::collections::HashSet;

/// Addresses of embedded pictures that are looked at, and their longest one.
const MAX_EMBEDDED: usize = 10_000;
const MAX_ADDRESS: usize = 500;

/// The addresses that a style loads.
pub(super) fn urls(style: &str) -> impl Iterator<Item = &str> {
    style.split("url(").skip(1).filter_map(|rest| {
        let (source, _) = rest.split_once(')')?;
        Some(source.trim_matches(['"', '\'', ' ']))
    })
}

/// The names of the pictures that a page takes from its own message. Both
/// spellings of "@" occur.
pub(crate) fn embedded(markup: &str) -> HashSet<String> {
    embedded_addresses(markup)
        .map(|(_, address)| address.replace("%40", "@"))
        .collect()
}

/// What follows each `cid:` in a page, and where it stands. An address without
/// an end is left out, so that a page full of them costs little.
pub(crate) fn embedded_addresses(markup: &str) -> impl Iterator<Item = (usize, &str)> {
    markup
        .match_indices("cid:")
        .take(MAX_EMBEDDED)
        .filter_map(|(at, scheme)| {
            let start = at + scheme.len();
            let rest = &markup[start..];
            let mut near = rest.bytes().take(MAX_ADDRESS + 1);
            let end =
                near.position(|sign| b"\"'()<>".contains(&sign) || sign.is_ascii_whitespace());
            let end = end.or((rest.len() <= MAX_ADDRESS).then_some(rest.len()))?;
            Some((start, &rest[..end]))
        })
}
