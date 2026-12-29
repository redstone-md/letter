//! How digits stand in a word: alone or behind signs that hide the rest.

use super::words::Word;

/// How the digits of a word stand there.
pub(super) enum Shown<'t> {
    Plain(&'t str),
    /// One sign before them. A list and a footnote begin so too.
    Marked(&'t str),
    Masked(&'t str),
}

pub(super) fn bare(word: &str) -> &str {
    word.trim_matches(|sign: char| !sign.is_alphanumeric())
}

/// The last digits of this word and what stands before them.
pub(super) fn shown<'t>(words: &[Word<'t>], at: usize) -> Option<Shown<'t>> {
    let word = words[at].1;
    let ended = word.trim_end_matches(|sign: char| !sign.is_alphanumeric());
    // "**4417**" is only printed bold.
    if word[ended.len()..].contains('*') {
        return None;
    }
    let ended = without_ending(ended);
    let head = ended.trim_end_matches(|sign: char| sign.is_ascii_digit());
    let digits = &ended[head.len()..];
    let head = head.trim_start_matches(['(', '[', '"', '„', '«', '“', '#', '№']);
    let head = head.rsplit(['\'', '’']).next().unwrap_or(head);
    if digits.is_empty() {
        return None;
    }
    if head.is_empty() {
        let is_hidden = at.checked_sub(1).is_some_and(|at| is_mask(words[at].1));
        return Some(if is_hidden {
            Shown::Masked(digits)
        } else {
            Shown::Plain(digits)
        });
    }
    if is_mask(head) {
        return Some(Shown::Masked(digits));
    }
    if ["*", "•", "…", "..", "..."].contains(&head) {
        return Some(Shown::Marked(digits));
    }
    // "19-2000145399/0800" is read as a whole.
    let is_joined = head
        .chars()
        .all(|sign| sign.is_ascii_digit() || "-/.".contains(sign));
    is_joined.then_some(Shown::Plain(digits))
}

/// "4417" of "4417-es", as Hungarian and Finnish decline a number.
fn without_ending(word: &str) -> &str {
    let stem = word.trim_end_matches(char::is_alphabetic);
    let digits = stem.trim_end_matches(['-', ':']);
    let is_declined = stem.len() < word.len() && digits.len() < stem.len();
    if is_declined { digits } else { word }
}

/// Signs that hide digits: "••••", "HR••", "2010XXXX". Not the end of "**Total:**",
/// which is printed bold.
fn is_mask(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '[']);
    let start = word.trim_end_matches(['*', '•', '●', '·', '∙', '×', 'x', 'X']);
    let signs = word[start.len()..].chars();
    let are_letters = signs.clone().any(|sign| sign.eq_ignore_ascii_case(&'x'));
    let is_country = start.len() >= 2 && start.bytes().take(2).all(|it| it.is_ascii_uppercase());
    let number = if is_country && !are_letters {
        &start[2..]
    } else {
        start
    };
    let least = if are_letters && start.is_empty() {
        3
    } else {
        2
    };
    signs.count() >= least && number.bytes().all(|sign| sign.is_ascii_digit())
}
