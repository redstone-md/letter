//! Numbers that name an account or a card.
//!
//! "Paid to: account ending 5520" is no quantity. Any other number there means
//! that the money goes elsewhere, however near the two are, so such numbers are
//! compared for being the same. What shows them is a word beside them, in any of
//! the languages, or the signs that hide the rest: "•••• 5520".

use super::{
    account_words::{ACCOUNT_WORDS, Ending, Noun, plain},
    digest,
    forms::is_bare_year,
    known::{PERHAPS, SURE},
    shown::{Shown, bare, shown},
    units::is_unit,
    words::Word,
};
use crate::model::figure::Figure;

/// How many of the last digits are told.
const LAST_DIGITS: std::ops::RangeInclusive<usize> = 3..=5;
/// The same behind signs that hide the rest.
const SHOWN_DIGITS: std::ops::RangeInclusive<usize> = 2..=8;
/// A number of its own has at least so many, in all its groups together.
const LEAST_DIGITS: usize = 4;
/// "19-2000145399/0800": with signs inside, fewer digits may be a date.
const LEAST_JOINED: usize = 9;
const GROUP: usize = 4;
/// "ending in 5520", "kończącą się na 5520".
const ENDING_REACH: usize = 3;
/// "The card of your family that ends in 5520".
const NAME_REACH: usize = 6;
/// "Order number ending 5520", but not "Order paid to Lipa, ending 5520".
const OTHER_REACH: usize = 3;

/// An account and the words it stands in.
pub(super) struct Account {
    pub figure: Figure,
    /// The first word that belongs to it.
    pub first: usize,
    /// The first word behind it.
    pub next: usize,
    /// Its number is no value then, whatever it looks like.
    pub is_sure: bool,
}

/// Reads the number at this word, if it names an account. `above` is what the
/// line before ends with.
pub(super) fn account(words: &[Word<'_>], at: usize, above: Option<Noun>) -> Option<Account> {
    let of_account = |reach: usize, end: usize| {
        nearest(words, reach, end).filter(|(_, noun)| *noun != Noun::Other)
    };
    let is_other = |found: Option<(usize, Noun)>| matches!(found, Some((_, Noun::Other)));
    match shown(words, at)? {
        Shown::Masked(digits) if SHOWN_DIGITS.contains(&digits.len()) => {
            let name = nearest(words, NAME_REACH, at);
            let first = name.map_or(at.saturating_sub(1), |(at, _)| at);
            (!is_other(name)).then(|| sure(words, first..at + 1, digits))
        }
        Shown::Marked(digits) if SHOWN_DIGITS.contains(&digits.len()) => {
            let (first, _) = of_account(NAME_REACH, at)?;
            Some(sure(words, first..at + 1, digits))
        }
        Shown::Plain(digits) => {
            let is_last = LAST_DIGITS.contains(&digits.len()) && !is_quantity(words, at, at + 1);
            if is_last && let Some((ending, is_enough)) = ending(words, at) {
                if is_other(nearest(words, OTHER_REACH, ending)) {
                    return None;
                }
                let behind = words.len().min(at + 1 + NAME_REACH);
                let name =
                    of_account(NAME_REACH, at).or_else(|| of_account(behind - at - 1, behind));
                if name.is_some() || (is_enough && !is_bare_year(digits)) {
                    let first = name.map_or(ending, |(name, _)| name.min(ending));
                    return Some(sure(words, first..at + 1, digits));
                }
            }
            named(words, at, above)
        }
        _ => None,
    }
}

fn sure(words: &[Word<'_>], at: std::ops::Range<usize>, digits: &str) -> Account {
    build(words, at, digits, SURE)
}

fn build(words: &[Word<'_>], at: std::ops::Range<usize>, digits: &str, base: i64) -> Account {
    let word = words[at.start].1;
    let name = noun(word).map_or_else(String::new, |_| plain(word));
    Account {
        figure: Figure {
            place: digest(&format!("account {base} {name}")),
            value: base + i64::from(digest(digits)),
        },
        first: at.start,
        next: at.end,
        is_sure: base == SURE,
    }
}

/// "Account no. 5520", and a table with the number below its name.
fn named(words: &[Word<'_>], at: usize, above: Option<Noun>) -> Option<Account> {
    let (digits, next) = whole(words, at)?;
    if is_bare_year(&digits) || is_quantity(words, at, next) {
        return None;
    }
    let before = (0..at).rev().find(|at| !is_passed(words[*at].1));
    let Some(before) = before else {
        let base = base(above.filter(|_| next == words.len())?)?;
        let mut account = build(words, at..next, &digits, base);
        account.figure.place = digest(&format!("account {base} above"));
        return Some(account);
    };
    if let Some(noun) = noun(words[before].1) {
        return Some(build(words, before..next, &digits, base(noun)?));
    }
    // "Account: Lipa, 5520" may be anything, unless it never changes.
    let (first, noun) = nearest(words, NAME_REACH, at)?;
    base(noun)?;
    Some(build(words, first..next, &digits, PERHAPS))
}

/// Where the accounts lie that such a word names.
fn base(noun: Noun) -> Option<i64> {
    match noun {
        Noun::Account => Some(SURE),
        Noun::Either => Some(PERHAPS),
        Noun::Other => None,
    }
}

/// The nearest word before `end` that says whose number follows.
fn nearest(words: &[Word<'_>], reach: usize, end: usize) -> Option<(usize, Noun)> {
    let from = end.saturating_sub(reach);
    let mut before = (from..end).rev();
    before.find_map(|at| Some((at, noun(words[at].1)?)))
}

/// Whether nothing but the word for a number and signs stands here.
fn is_passed(word: &str) -> bool {
    !word.contains(|sign: char| sign.is_ascii_digit()) && ACCOUNT_WORDS.is_number(word)
}

/// All digits of a number in groups of four, and the word behind it.
fn whole(words: &[Word<'_>], at: usize) -> Option<(String, usize)> {
    let word = bare(words[at].1);
    let digits: String = word.chars().filter(char::is_ascii_digit).collect();
    let is_joined = digits.len() < word.len();
    let is_clean = word
        .chars()
        .all(|sign| sign.is_ascii_digit() || "-/.".contains(sign));
    if !is_clean || (is_joined && digits.len() < LEAST_JOINED) {
        return None;
    }
    let mut digits = digits;
    let mut next = at + 1;
    while !is_joined && let Some((_, group)) = words.get(next) {
        let group = bare(group);
        if group.len() != GROUP || !group.bytes().all(|digit| digit.is_ascii_digit()) {
            break;
        }
        digits.push_str(group);
        next += 1;
    }
    (digits.len() >= LEAST_DIGITS).then_some((digits, next))
}

/// "4 417 EUR" and "EUR 4417" say how much.
fn is_quantity(words: &[Word<'_>], at: usize, next: usize) -> bool {
    let is_measure = |at: usize| words.get(at).is_some_and(|(_, word)| is_unit(word));
    let is_group = |(_, word): &Word<'_>| {
        let digits = word.bytes().take_while(u8::is_ascii_digit).count();
        digits == 3 && !word[digits..].starts_with(char::is_alphabetic)
    };
    is_measure(next)
        || at.checked_sub(1).is_some_and(is_measure)
        || (bare(words[at].1).len() <= 3 && words.get(next).is_some_and(is_group))
}

/// The word that says that these are the last digits, and whether it needs no
/// name of an account beside it.
fn ending(words: &[Word<'_>], at: usize) -> Option<(usize, bool)> {
    let before = (at.saturating_sub(ENDING_REACH)..at).rev();
    let found = before.map(|at| (at, ACCOUNT_WORDS.ending(words[at].1)));
    let mut found = found.filter_map(|(at, end)| Some((at, end?)));
    if let Some((ending, sort)) = found.next() {
        return Some((ending, sort == Ending::Certain));
    }
    let mut behind = words.iter().skip(at + 1).take(ENDING_REACH);
    let is_behind = behind.any(|(_, word)| ACCOUNT_WORDS.is_behind(word));
    is_behind.then_some((at, false))
}

fn noun(word: &str) -> Option<Noun> {
    ACCOUNT_WORDS.noun(word)
}

/// What the last words of a line call the number in the next one.
pub(super) fn name_of_line(words: &[Word<'_>]) -> Option<Noun> {
    let last = words.iter().rev().find(|(_, word)| !is_passed(word))?;
    noun(last.1)
}

#[cfg(test)]
mod tests {
    use super::super::lines::Lines;
    use crate::domain::figures::known::is_account;

    /// The words around the account that the line names.
    fn account(line: &str) -> Option<&str> {
        let found = Lines::default().read(line).into_iter();
        let mut accounts = found.filter(|(figure, ..)| is_account(figure.value));
        accounts.next().map(|(_, start, end)| &line[start..end])
    }

    /// One line for each language as mail writes it.
    #[test]
    fn the_last_digits_of_an_account_are_known_in_every_language() {
        let lines = include_str!("../../../tests/corpus/accounts.txt").lines();
        let missed: Vec<&str> = lines.filter(|line| account(line).is_none()).collect();
        assert!(missed.is_empty(), "{missed:#?}");
    }

    #[test]
    fn other_numbers_are_no_accounts() {
        for line in include_str!("../../../tests/corpus/not_accounts.txt").lines() {
            assert_eq!(account(line), None, "{line}");
        }
    }

    #[test]
    fn a_quote_reaches_from_the_name_to_the_digits() {
        assert_eq!(account("Bank: Lipa, ending 0913."), Some("ending 0913."));
        let line = "Paid 210 EUR to account no. 4417 now";
        assert_eq!(account(line), Some("account no. 4417"));
        let mut lines = Lines::default();
        lines.read("Account number");
        assert!(is_account(lines.read("55201234")[0].0.value));
    }
}
