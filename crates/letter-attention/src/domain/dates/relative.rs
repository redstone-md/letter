//! "24 hours", "three working days", "týden".

use super::super::demand::{Text, Vocabulary};

/// Longer spans are no deadlines ("within 100 years").
const MOST_DAYS: u32 = 3 * 366;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amount {
    pub count: u32,
    pub unit: Unit,
    pub is_working: bool,
    /// The number was left out: "do týdne".
    pub is_implied: bool,
}

/// Reads an amount at word `at`; also returns the word after it.
pub fn amount(text: &Text, words: &Vocabulary, at: usize) -> Option<(Amount, usize)> {
    let sentence = text.tokens().get(at)?.sentence;
    let end = text.sentence(sentence).end;
    let (count, mut next) =
        number(text, words, at, end).map_or((None, at), |(count, next)| (Some(count), next));
    let mut is_working = false;
    while next < end && next < at + 7 {
        let word = text.word(next)?;
        is_working |= words.working.has(word);
        if let Some(unit) = unit(words, word) {
            let amount = Amount {
                count: count.unwrap_or(1),
                unit,
                is_working,
                is_implied: count.is_none(),
            };
            return amount.is_sensible().then_some((amount, next + 1));
        }
        // "3-х дней", "14-ti dnů", "24 (twenty-four) hours"
        let is_ending = word.chars().count() <= 2 && count.is_some();
        let is_number = number_word(words, word).is_some() && count.is_some();
        let is_filler = words.working.has(word) || words.filler.has(word);
        if !(is_ending || is_number || is_filler || TENS.contains(&word)) {
            return None;
        }
        next += 1;
    }
    None
}

/// Written out behind or before the digits, where only the digits are read.
const TENS: [&str; 5] = ["twenty", "forty", "thirty", "двадцати", "двадцяти"];

/// Czech letters of authorities write their spans out, and hours are spoken;
/// the word lists stop at ten. Beginnings of words.
const LARGER: [(&str, u32); 16] = [
    ("eleven", 11),
    ("twelve", 12),
    ("одиннадцат", 11),
    ("двенадцат", 12),
    ("одинадцят", 11),
    ("дванадцят", 12),
    ("jedenact", 11),
    ("ctyriadvacet", 24),
    ("osmactyricet", 48),
    ("dvanact", 12),
    ("ctrnact", 14),
    ("patnact", 15),
    ("dvacet", 20),
    ("tricet", 30),
    ("sedesat", 60),
    ("devadesat", 90),
];

fn number(text: &Text, words: &Vocabulary, at: usize, end: usize) -> Option<(u32, usize)> {
    let mut written = None;
    for index in at..end.min(at + 4) {
        let word = text.word(index)?;
        if let Some(count) = digits(word) {
            return Some((count, fraction(text, index).unwrap_or(index + 1)));
        }
        match number_word(words, word) {
            Some(count) => written = written.or(Some((count, index + 1))),
            None if TENS.contains(&word) => {}
            None => break,
        }
    }
    written
}

/// The word after "1,5"; the part behind the comma is left out, which is early.
fn fraction(text: &Text, at: usize) -> Option<usize> {
    let touches = |index: usize| {
        let tokens = text.tokens();
        Some(tokens.get(index)?.end == tokens.get(index + 1)?.start)
    };
    let is_digit = text.word(at + 2)?.parse::<u8>().is_ok();
    (text.word(at + 1)? == "," && is_digit && touches(at)? && touches(at + 1)?).then_some(at + 3)
}

/// "24", "1.5" as 1, and the earlier end of "24-48".
fn digits(word: &str) -> Option<u32> {
    let first = word.split_once(['-', '.']).map_or(word, |(first, _)| first);
    (first.len() <= 4).then(|| first.parse().ok()).flatten()
}

pub(super) fn number_word(words: &Vocabulary, word: &str) -> Option<u32> {
    if let Some((_, count)) = LARGER.iter().find(|(start, _)| word.starts_with(start)) {
        return Some(*count);
    }
    let found = words.numbers.iter().position(|number| number.has(word))?;
    u32::try_from(found + 1).ok()
}

fn unit(words: &Vocabulary, word: &str) -> Option<Unit> {
    [
        (&words.minute, Unit::Minute),
        (&words.hour, Unit::Hour),
        (&words.day, Unit::Day),
        (&words.week, Unit::Week),
        (&words.month, Unit::Month),
    ]
    .into_iter()
    .find_map(|(set, unit)| set.has(word).then_some(unit))
}

impl Amount {
    fn is_sensible(self) -> bool {
        let most = match self.unit {
            Unit::Minute => MOST_DAYS * 24 * 60,
            Unit::Hour => MOST_DAYS * 24,
            Unit::Day => MOST_DAYS,
            Unit::Week => MOST_DAYS / 7,
            Unit::Month => MOST_DAYS / 30,
        };
        self.count > 0 && self.count <= most
    }
}
