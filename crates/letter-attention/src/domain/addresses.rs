//! Addresses and accounts of somebody else in the notice of a sender.
//!
//! "Copies of your mail now go to ...", "we pay to ... from now on": the words
//! may be as friendly as they like, the place where something goes is news when
//! the sender never named it. This holds in every language.

use letter_core::{Alternative, SectionKind, SourceRange};
use sha2::{Digest, Sha256};

use super::{
    figures::words_of,
    mask::within,
    organisation::{domain_of, is_same_owner},
};

/// Of a long text only the beginning is searched.
const MAX_BYTES: usize = 32 * 1024;
const MOST: usize = 10;
/// Who named so many different ones, such as the form of a web page, names a
/// new one each time.
const ENOUGH: usize = 5;
/// Shortest and longest bank account of ISO 13616.
const ACCOUNT: std::ops::RangeInclusive<usize> = 15..=34;
/// "CZ65", the start of every account.
const START: usize = 4;
const GROUP: usize = 4;

/// Every foreign address and bank account that the sender wrote now, with a
/// digest of each. `is_mine` knows the addresses of the user.
pub(crate) fn addresses(
    part: &Alternative,
    sender: &str,
    is_mine: impl Fn(&str) -> bool,
) -> Vec<(u32, SourceRange)> {
    let own = domain_of(sender);
    let is_foreign = |email: &str| {
        domain_of(email).is_some_and(|domain| {
            domain.contains('.')
                && !own.as_ref().is_some_and(|own| is_same_owner(own, &domain))
                && !is_mine(email)
        })
    };
    let mut left = MAX_BYTES;
    let mut found = Vec::new();
    for (offset, piece) in part.pieces(SectionKind::Newest) {
        let piece = within(piece, left);
        left -= piece.len();
        let mut words = words_of(piece).into_iter().peekable();
        while let Some((at, word)) = words.next() {
            if found.len() == MOST {
                return found;
            }
            let plain = word.trim_start_matches(|sign: char| !sign.is_alphanumeric());
            let start = at + word.len() - plain.len();
            let plain = plain.trim_end_matches(|sign: char| !sign.is_alphanumeric());
            let (name, end) = if plain.contains('@') {
                if !is_foreign(plain) {
                    continue;
                }
                (plain.to_lowercase(), start + plain.len())
            } else {
                let mut account = plain.to_owned();
                let mut end = start + plain.len();
                while account.len() % GROUP == 0
                    && is_start(&account)
                    && let Some((at, next)) = words.next_if(|(_, next)| is_group(next))
                {
                    let next = next.trim_end_matches(|sign: char| !sign.is_alphanumeric());
                    account.push_str(next);
                    end = at + next.len();
                }
                if !is_account(&account) {
                    continue;
                }
                (account, end)
            };
            let source = SourceRange {
                part: part.kind.into(),
                start: offset + start,
                end: offset + end,
            };
            found.push((digest(&name), source));
        }
    }
    found
}

/// The first one that the sender never named, unless he names others each time.
pub(crate) fn new_one(found: &[(u32, SourceRange)], mut earlier: Vec<u32>) -> Option<SourceRange> {
    earlier.sort_unstable();
    earlier.dedup();
    if earlier.len() >= ENOUGH {
        return None;
    }
    let mut found = found.iter();
    found
        .find(|(address, _)| earlier.binary_search(address).is_err())
        .map(|(_, source)| *source)
}

fn is_start(account: &str) -> bool {
    let mut signs = account.bytes();
    signs.by_ref().take(2).all(|sign| sign.is_ascii_uppercase())
        && signs.take(START - 2).all(|sign| sign.is_ascii_digit())
}

fn is_group(word: &str) -> bool {
    let word = word.trim_end_matches(|sign: char| !sign.is_alphanumeric());
    (1..=GROUP).contains(&word.len())
        && word
            .bytes()
            .all(|sign| sign.is_ascii_digit() || sign.is_ascii_uppercase())
}

/// An international account proves itself: moved to the end, its start makes
/// the whole number leave 1 when divided by 97.
fn is_account(account: &str) -> bool {
    if !ACCOUNT.contains(&account.len()) || !account.is_ascii() || !is_start(account) {
        return false;
    }
    let (start, rest) = account.split_at(START);
    let mut signs = rest.chars().chain(start.chars());
    let left = signs.try_fold(0, |left, sign| {
        let value = sign.to_digit(36).filter(|_| !sign.is_ascii_lowercase())?;
        let shift = if value < 10 { 10 } else { 100 };
        Some((left * shift + value) % 97)
    });
    left == Some(1)
}

fn digest(text: &str) -> u32 {
    let hash = Sha256::digest(text.as_bytes());
    let four = hash.first_chunk().copied().unwrap_or_default();
    u32::from_le_bytes(four)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_proves_itself() {
        assert!(is_account("CZ6508000000192000145399"));
        assert!(!is_account("CZ6508000000192000145398"));
        assert!(!is_account("CZ65"));
        assert!(!is_account("PF713254881902771"));
    }
}
