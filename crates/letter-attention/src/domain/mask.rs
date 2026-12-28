//! Sentences without their numbers, names and dates.
//!
//! Two notices with the same wording must give the same masks, whatever server,
//! date or reference they name. Everything else has to stay different: a mask
//! that is too wide would hide a new sentence behind an approved one. A zero and
//! a share near the whole are such differences too, see `figures`.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use regex::{Captures, Regex};
use unicode_segmentation::UnicodeSegmentation;

use self::calendar::{AFTER_TIME, MONTHS, SHORT_WEEKDAYS, WEEKDAYS, unit};
use super::sentences::tells_outcome;

mod calendar;
mod figures;
mod lines;
mod links;
mod offsets;
mod telling;
mod tokens;

use figures::{TELLING, ZERO, sign_of};
use lines::Before;
pub(crate) use links::link_domain;
use offsets::Masked;
use tokens::{is_joint, tokens};

/// Stands for everything that may change from one notice to the next.
const CHANGING: char = '#';
/// Text and sentences beyond this are not compared; the text then counts as
/// incomplete.
const MAX_BYTES: usize = 512 * 1024;
const MAX_SENTENCES: usize = 4_000;
/// Shorter names are ordinary words too often.
const MIN_NAME: usize = 3;
/// Digits at the end of an account; longer numbers belong to references.
const MOST_DIGITS: usize = 2;
/// "Yes", "Not needed": it only speaks together with what stands before it.
const SHORT_WORDS: usize = 2;

/// Numbers side by side, and "1 hour 5 min", which is a longer "55 min".
static NEIGHBOURS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        [\#\x{e000}]
        (?:\x20(?:day|hour|min),?(?:\x20(?:and|a|и|і|та))?\x20[\#\x{e000}])+\x20(hour|min|sec)\b
        |\#(?:[.,]?\s?\#)+
        ",
    )
    .expect("constant pattern")
});

static PARAGRAPH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n\s*\n").expect("constant pattern"));

/// A line may consist of nothing but a green or a red mark.
static SYMBOL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\p{Extended_Pictographic}\x{2190}-\x{21ff}\x{2700}-\x{27bf}]")
        .expect("constant pattern")
});

pub(crate) struct Masker {
    /// Lowercase words: the user's names and the names of own servers.
    names: HashSet<String>,
    /// Whether "deploy1" and "root9" are two words and not one changing name.
    keeps_stems: bool,
}

/// The masked sentences of one text, in order, each once.
#[derive(Default)]
pub(crate) struct Sentences {
    pub list: Vec<Sentence>,
    /// False when the text was longer than Letter compares.
    pub is_complete: bool,
}

pub(crate) struct Sentence {
    /// What the quiet gate compares. A short sentence carries the ones before
    /// it, which it answers.
    pub mask: String,
    /// What names the text: the mask without the sentences before it.
    pub alone: String,
    /// As it stands in the mail, on one line.
    pub words: String,
    /// The same with the sentences it belongs to.
    pub in_context: String,
    /// How often the text has it.
    pub count: u32,
}

impl Masker {
    pub fn new<'n>(names: impl IntoIterator<Item = &'n str>) -> Self {
        let names = names
            .into_iter()
            .flat_map(|name| name.split(|sign: char| sign.is_whitespace() || sign == ','))
            .filter(|word| word.chars().count() >= MIN_NAME)
            .map(str::to_lowercase)
            // The sender writes the name in "To", and must not hide news there.
            .filter(|word| !tells_outcome(word))
            .collect();
        Self {
            names,
            keeps_stems: false,
        }
    }

    /// Lets the letters before a short number count, see `keeps_stems`. Nothing
    /// but the text vouches for a sender that nobody confirmed.
    pub fn keep_stems(mut self) -> Self {
        self.keeps_stems = true;
        self
    }

    /// One line, such as a subject, as the quiet gate compares it.
    pub fn line(&self, text: &str) -> String {
        let masked = self.mask(&one_line(within(text, MAX_BYTES)));
        masked.text.to_lowercase()
    }

    pub fn sentences(&self, text: &str) -> Sentences {
        let read = within(text, MAX_BYTES).replace('\r', "");
        let mut found = Sentences {
            list: Vec::new(),
            is_complete: text.len() <= MAX_BYTES,
        };
        let mut known = HashMap::new();
        let mut before = Before::default();
        let paragraphs: Vec<String> = PARAGRAPH.split(&read).map(one_line).collect();
        for paragraph in &paragraphs {
            // Masked first: "Traffic is down. 192.0.2.1 is ..." must be divided
            // at the same places whatever stands for the number.
            let masked = self.mask(paragraph);
            for (start, sentence) in masked.text.split_sentence_bound_indices() {
                let end = start + sentence.trim_end().len();
                let start = end - sentence.trim().len();
                let sentence = sentence.trim().to_lowercase();
                if !says_something(&sentence) {
                    continue;
                }
                let words = paragraph.get(masked.places(start, end)).unwrap_or_default();
                let alone = sentence.clone();
                let is_short = is_short(&sentence);
                let (mask, in_context) = before.join(sentence, words, is_short);
                if let Some(place) = known.get(&mask) {
                    let again: Option<&mut Sentence> = found.list.get_mut(*place);
                    again.into_iter().for_each(|sentence| sentence.count += 1);
                    continue;
                }
                if known.len() == MAX_SENTENCES {
                    found.is_complete = false;
                    return found;
                }
                known.insert(mask.clone(), found.list.len());
                found.list.push(Sentence {
                    mask,
                    alone,
                    words: words.to_owned(),
                    in_context,
                    count: 1,
                });
            }
        }
        found
    }

    fn mask(&self, text: &str) -> Masked {
        let mut masked = Masked::default();
        let mut end = 0;
        for (start, token) in tokens(text) {
            masked.text.push_str(&text[end..start]);
            end = start + token.len();
            let is_word = token
                .chars()
                .all(|sign| !sign.is_numeric() && !is_joint(sign));
            let new = if is_word {
                self.word(token, &text[end..], &masked.text)
            } else {
                let (minus, token) = match token.strip_prefix('-') {
                    Some(number) if is_negative(&text[..start], number) => ("-", number),
                    _ => ("", token),
                };
                let sign = sign_of(token, &text[end..]);
                let stem = self.stem(token);
                let new = telling::replacement(token, sign, &self.names);
                format!("{minus}{stem}{new}")
            };
            masked.replace(&new, end);
        }
        masked.text.push_str(&text[end..]);
        // A date with a time and a list of ports are one changing thing.
        masked.collapse(&NEIGHBOURS, joined)
    }

    /// "root" of "root9", unless the word is a name of the user.
    fn stem<'t>(&self, token: &'t str) -> &'t str {
        let stem = token.trim_end_matches(|sign: char| sign.is_ascii_digit());
        let is_word = stem.chars().count() >= MIN_NAME
            && token.len() - stem.len() <= MOST_DIGITS
            && stem.chars().all(char::is_alphabetic);
        if self.keeps_stems && is_word && !self.names.contains(&token.to_lowercase()) {
            stem
        } else {
            ""
        }
    }

    fn word(&self, word: &str, rest: &str, masked: &str) -> String {
        let lower = word.to_lowercase();
        let key = lower.as_str();
        let before = masked.trim_end_matches([' ', '.', ',']);
        let follows_number = masked.len() - before.len() <= 2 && before.ends_with(CHANGING);
        let is_before_number = rest
            .trim_start_matches([' ', '.', ','])
            .starts_with(|sign: char| sign.is_numeric());
        let is_date = (MONTHS.contains(key) && (follows_number || is_before_number))
            || (SHORT_WEEKDAYS.contains(key) && is_before_number)
            || WEEKDAYS.contains(key);
        let is_time = follows_number && AFTER_TIME.contains(key);
        if is_date || is_time || self.names.contains(key) {
            return CHANGING.to_string();
        }
        let number = masked.strip_suffix(' ').unwrap_or_default();
        unit(key)
            .filter(|_| number.ends_with(is_number))
            .unwrap_or(word)
            .to_owned()
    }
}

/// "-5", but not the end of "web-5".
fn is_negative(before: &str, number: &str) -> bool {
    number.starts_with(|sign: char| sign.is_numeric())
        && before
            .chars()
            .next_back()
            .is_none_or(|sign| sign.is_whitespace() || "([=:".contains(sign))
}

/// The same with every number alike, also none at all and the whole. Only good
/// for finding what resembles a text, never for lowering a mail.
pub(crate) fn loosened(mask: &str) -> String {
    if !mask.contains(TELLING) {
        return mask.to_owned();
    }
    let alike = mask.replace(TELLING, "#");
    NEIGHBOURS.replace_all(&alike, joined).into_owned()
}

/// What stands for numbers side by side.
fn joined(numbers: &Captures<'_>) -> String {
    let sign = if numbers[0].contains(CHANGING) {
        CHANGING
    } else {
        ZERO
    };
    match numbers.get(1) {
        Some(unit) => format!("{sign} {}", unit.as_str()),
        None => sign.to_string(),
    }
}

fn is_number(sign: char) -> bool {
    sign == CHANGING || TELLING.contains(&sign)
}

fn is_mark(sign: char) -> bool {
    sign.is_alphanumeric() || is_number(sign)
}

/// Lines and bullets are only drawn.
fn says_something(sentence: &str) -> bool {
    sentence.contains(is_mark) || SYMBOL.is_match(sentence)
}

fn is_short(sentence: &str) -> bool {
    let words = sentence.split(' ').filter(|word| word.contains(is_mark));
    words.take(SHORT_WORDS + 1).count() <= SHORT_WORDS
}

/// The beginning of a text, cut on a character boundary.
pub(crate) fn within(text: &str, bytes: usize) -> &str {
    &text[..text.floor_char_boundary(bytes)]
}

/// Joins wrapped lines.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
