//! Which number of a line belongs to which words.

use std::ops::Range;

use super::{
    account_words::Noun,
    accounts::{account, name_of_line},
    digest,
    forms::{is_bare_year, is_date, is_reference, pair},
    reading::{BETWEEN_GROUPS, is_group, is_open_group, name, time, value},
    units::{is_day_and_month, is_money, is_unit},
    words::{Word, apart},
};
use crate::model::figure::Figure;

/// A figure with the bytes from the word before to the word after.
type Found = (Figure, usize, usize);

/// Reads the lines of a text one after another.
#[derive(Default)]
pub(super) struct Lines {
    /// The last word of the lines above and how many numbers stood below it.
    /// Many reports have the name in one line and its value in the next.
    above: (String, usize),
    /// Whether that word names an account.
    above_is: Option<Noun>,
    /// A number was neither a value nor of a form that is none.
    pub has_unread: bool,
}

/// The words that name the place of a number.
struct Label {
    /// Where the quote begins.
    first: usize,
    name: String,
}

impl Lines {
    pub fn read(&mut self, line: &str) -> Vec<Found> {
        let words = apart(line);
        let mut found = Vec::new();
        let mut at = 0;
        while let Some((_, word)) = words.get(at) {
            let first = at;
            at += 1;
            if !has_digit(word) {
                continue;
            }
            if let Some(account) = account(&words, first, self.above_is) {
                let (last, end) = words[account.next - 1];
                found.push((account.figure, words[account.first].0, last + end.len()));
                if account.is_sure {
                    at = account.next;
                    continue;
                }
            }
            let next = words.get(at).map(|(_, next)| *next);
            if next.is_some_and(|next| is_day_and_month(word, next)) {
                at += 1;
                continue;
            }
            if let Some(pair) = pair(word) {
                if !is_date(pair, is_labelled(&words, first)) {
                    self.add_pair(&words, first, pair, &mut found);
                }
                continue;
            }
            let mut number = (*word).to_owned();
            while is_open_group(&number) && words.get(at).is_some_and(|(_, next)| is_group(next)) {
                number.push(BETWEEN_GROUPS);
                number.push_str(words[at].1);
                at += 1;
            }
            if is_bare_year(&number) && !is_counted(&words, first, at) {
                continue;
            }
            let Some((value, unit)) = time(&number).or_else(|| value(&number)) else {
                self.has_unread |= !is_reference(&number);
                continue;
            };
            found.push(self.figure(&words, first..at, value, unit));
        }
        self.pass(&words);
        found
    }

    /// The figure of a number in these words, with the unit grown to it.
    fn figure(&mut self, words: &[Word<'_>], at: Range<usize>, value: i64, grown: String) -> Found {
        let (first, next) = (at.start, at.end);
        let has_own_unit = !grown.is_empty();
        let mut before = first.checked_sub(1);
        let mut after = words.get(next).filter(|_| !has_own_unit);
        let mut unit = after.map_or(grown, |(_, word)| name(word));
        // "Total: EUR 500 Lipa" and "Total: 500 EUR" are one place.
        let is_leading = |at: &usize| {
            let is_taken = at.checked_sub(1).is_some_and(|at| has_digit(words[at].1));
            is_unit(words[*at].1) && !is_taken
        };
        if let Some(leading) = before.filter(is_leading).filter(|_| !has_own_unit) {
            unit = name(words[leading].1);
            before = leading.checked_sub(1);
            after = None;
        }
        let label = self.label(words, first, before, unit.is_empty().then_some(next));
        let figure = Figure {
            place: digest(&format!("{} # {unit}", label.name)),
            value,
        };
        let from = words[label.first].0;
        let (last, word) = words[if after.is_some() { next } else { next - 1 }];
        (figure, from, last + word.len())
    }

    /// The nearest word before the number, whatever signs and other numbers
    /// stand between them: "Pouls : 72", "| Pulse | 72 |", "9 / 14".
    fn label(
        &mut self,
        words: &[Word<'_>],
        first: usize,
        before: Option<usize>,
        nameless: Option<usize>,
    ) -> Label {
        let mut passed = 0;
        for at in (0..before.map_or(0, |at| at + 1)).rev() {
            let name = name(words[at].1);
            if !name.is_empty() {
                return Label {
                    first: at,
                    name: numbered(name, passed),
                };
            }
            passed += usize::from(has_digit(words[at].1));
        }
        let first = before.unwrap_or(first);
        let Some(next) = nameless else {
            let name = String::new();
            return Label { first, name };
        };
        let sign = signs_beside(words, first, next);
        if !sign.is_empty() {
            return Label { first, name: sign };
        }
        self.above.1 += 1;
        let name = numbered(format!("{}\n", self.above.0), self.above.1);
        Label { first, name }
    }

    /// "120/80" are two values, and either may be the bad one.
    fn add_pair(
        &mut self,
        words: &[Word<'_>],
        at: usize,
        (one, other): (i64, i64),
        found: &mut Vec<Found>,
    ) {
        let label = self.label(words, at, at.checked_sub(1), Some(at + 1));
        let (start, word) = words[at];
        for (value, side) in [(one, "/ #"), (other, "# /")] {
            let place = digest(&format!("{} {side}", label.name));
            let from = words[label.first].0;
            found.push((Figure { place, value }, from, start + word.len()));
        }
    }

    fn pass(&mut self, words: &[Word<'_>]) {
        let mut names = words.iter().rev().filter(|(_, word)| !has_digit(word));
        if let Some(last) = names.find_map(|(_, word)| Some(name(word)).filter(|it| !it.is_empty()))
        {
            self.above = (last, 0);
            self.above_is = name_of_line(words);
        }
    }
}

fn has_digit(word: &str) -> bool {
    word.contains(|sign: char| sign.is_ascii_digit())
}

fn numbered(name: String, passed: usize) -> String {
    match passed {
        0 => name,
        passed => format!("{name} {passed}"),
    }
}

fn is_labelled(words: &[Word<'_>], at: usize) -> bool {
    let before = at.checked_sub(1).map(|at| words[at].1);
    before.is_some_and(|word| word.ends_with([':', '=']))
}

/// Whether four digits are a value and no year: "2026 EUR", "$2026", "Files:
/// 1950". Never in the line of a copyright.
fn is_counted(words: &[Word<'_>], at: usize, next: usize) -> bool {
    let is_copyright = |(_, word): &Word<'_>| {
        word.contains('©') || ["(c)", "copyright"].contains(&word.to_lowercase().as_str())
    };
    if words.iter().any(is_copyright) {
        return false;
    }
    let before = at.checked_sub(1).map(|at| words[at].1);
    let after = words.get(next).map(|(_, word)| *word);
    let is_labelled = before.is_some_and(|word| word.ends_with(':')) && after.is_none();
    is_labelled
        || words[at].1.contains(is_money)
        || before.is_some_and(is_unit)
        || after.is_some_and(is_unit)
}

/// "₴" of "2 400 ₴", where no word names the place.
fn signs_beside(words: &[Word<'_>], first: usize, next: usize) -> String {
    let beside = first.saturating_sub(1)..words.len().min(next + 1);
    let signs = words[beside].iter().flat_map(|(_, word)| word.chars());
    signs.filter(|sign| is_money(*sign)).take(1).collect()
}

#[cfg(test)]
mod tests {
    use super::{super::reading::TIMES, *};

    fn values(line: &str) -> Vec<i64> {
        let found = Lines::default().read(line).into_iter();
        found.map(|(figure, ..)| figure.value).collect()
    }

    fn places(line: &str) -> Vec<u32> {
        let found = Lines::default().read(line).into_iter();
        found.map(|(figure, ..)| figure.place).collect()
    }

    #[test]
    fn reads_amounts_and_leaves_dates_and_references_out() {
        for (line, expected) in [
            ("Stored: 212.4 GB", vec![212_400]),
            ("Saldo: -1.980,12 €", vec![-1_980_120]),
            ("Files: 1 962 changed", vec![1_962_000]),
            ("Kwota: 4 890,00 PLN", vec![4_890_000]),
            ("Disk: 199GB (75%)", vec![199_000, 75_000]),
            ("Bezahlt: 640,00 ₴", vec![640_000]),
            ("Stored: 1950 GB", vec![1_950_000]),
            ("Files: 2031", vec![2_031_000]),
            ("Total: $2050", vec![2_050_000]),
            ("Freezer: –18 °C", vec![-18_000]),
            ("Departure 08:52", vec![TIMES + 532]),
            ("From 11.12.2026, 192.0.2.7", vec![]),
            ("Since 1950 we have baked bread", vec![]),
            ("Ke dni 1. 12. 2026: 140 kWh", vec![140_000]),
            ("© 2026 EUR Ltd", vec![]),
            ("Ticket #826 of 2026-11-12, BX-7215", vec![]),
            ("© 2026 Tide Ltd", vec![]),
            ("Puls=72", vec![72_000]),
            ("Tension : 120/80", vec![120_000, 80_000]),
            ("Copied: 9/14", vec![9_000, 14_000]),
            ("Come on 24/12 or 09/03", vec![]),
            ("http://shop.example/?id=482", vec![]),
        ] {
            assert_eq!(values(line), expected, "{line}");
        }
    }

    /// The name of a payee must not hide the amount beside it.
    #[test]
    fn a_place_is_named_by_the_words_beside_it() {
        assert_eq!(places("Größe: 41 GB"), places("Größe: 0 GB"));
        assert_ne!(places("Größe: 41 GB"), places("Fehler: 41"));
        assert_eq!(places("Total: EUR 41 Lipa"), places("Total: 900 EUR"));
        assert_eq!(
            places("Paid 210 Kč to Lipa, balance 9 100 Kč"),
            places("Paid 184 000 Kč to Market One Ltd, balance 212 Kč"),
        );
    }

    #[test]
    fn a_lone_sign_or_a_new_line_does_not_part_a_name_from_its_number() {
        for line in [
            "Puls : 72",
            "Puls = 72",
            "Puls=72",
            "| Puls | 72 |",
            "Puls - 72",
        ] {
            assert_eq!(places(line), places("Puls: 900"), "{line}");
        }
        let below = |name: &str, line: &str| {
            let mut lines = Lines::default();
            lines.read(name);
            lines.read(line)[0].0.place
        };
        assert_eq!(below("Puls", "72"), below("Puls", "900"));
        assert_ne!(below("Puls", "72"), below("Fehler", "72"));
    }
}
