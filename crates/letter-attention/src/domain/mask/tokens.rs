//! The words of a line that may stand for something that changes.

use std::sync::LazyLock;

use super::within;
use crate::domain::expression::Expression;

const MAX_WORD: usize = 1_000;

/// Divides a text into links, addresses, hosts, words with numbers and other
/// words. The first branch that fits wins. It has neither groups nor word
/// boundaries: both would cost ten times the time on Cyrillic text.
pub(super) static TOKEN: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r#"(?x)
        (?i:https?://|www\.)[^\s<>"]*[^\s<>".,;:!?)\]']
        |[\w.+%-]+@[\w-]+(?:\.[\w-]+)+
        |(?:[A-Za-z0-9_-]+\.)+[a-z]{2,}
        |(?:[0-9A-Fa-f]{0,4}:){2,7}[0-9A-Fa-f]{0,4}
        |[\p{L}_-]*\d+(?:[.,:/\x{a0}\x{202f}]\d+)*[\p{L}\p{N}_-]*
        |[\p{L}\p{M}_]+(?:[’'-][\p{L}\p{M}_]+)*
        "#,
    )
    .expect("constant pattern")
});

/// The tokens of one line with their places. The pattern looks far ahead for an
/// "@", so it is run on every word alone and on pieces of absurdly long ones.
/// Otherwise 500 KB without a space would take minutes.
pub(super) fn tokens(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = line;
    let pieces = std::iter::from_fn(move || {
        let piece = within(rest, MAX_WORD).split_inclusive(' ').next()?;
        let start = line.len() - rest.len();
        rest = &rest[piece.len()..];
        Some((start, piece))
    });
    pieces.flat_map(|(start, piece)| {
        TOKEN
            .find_iter(piece)
            .map(move |token| (start + token.start(), token.as_str()))
    })
}

/// Signs that only links, addresses and hosts have.
pub(super) fn is_joint(sign: char) -> bool {
    matches!(sign, '.' | ':' | '@' | '/')
}
