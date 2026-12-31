//! Words that must come back letter for letter. The engine once lost a zero of
//! an account number, so it only sees marks like X1 in their place.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;

/// Links, addresses, accounts, telephone numbers, codes and order numbers.
/// Dates, times and sums go to the engine, which writes them in the way of the
/// other language. Words that mix alphabets or hide signs are kept as well: a
/// translation would clean a forged name and make it look real.
static KEPT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?:(?i:https?://|www\.)[^\s<>]*[^\s<>.,;:!?)\]}'»“”"])"#,
        r"|[\w.+-]+@[\w-]+(?:\.[\w-]+)+",
        r"|\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b",
        r"|\+\d[\d ()-]{6,}\d",
        r"|\b[\w-]+(?:\.[\w-]+)*\.[a-z]{2,24}\b(?:/[^\s<>]*[^\s<>.,;:!?)\]}])?",
        r"|\S*[\u{200B}-\u{200F}\u{202A}-\u{202E}\u{2060}-\u{2069}\u{FEFF}]\S*",
        r"|\b\w*(?:\p{Latin}\w*[\p{Cyrillic}\p{Greek}]|[\p{Cyrillic}\p{Greek}]\w*\p{Latin})\w*\b",
        r"|\b\d+(?:[-/]\d+)*[-/]\d{4,}(?:/\d+)*\b|\b\d{5,}(?:[-/]\d+)*\b",
        r"|\b(?i:[A-Z]+[-_/]?\d[\w/-]*|\d+[-_/][A-Z]+[\w/-]*|[a-z]+(?:-[a-z]+)*-\d+)\b",
    ))
    .expect("the pattern was tested")
});

struct Mark {
    /// In the text with marks.
    place: Range<usize>,
    name: String,
    /// In the original text.
    word: Range<usize>,
}

/// A paragraph with marks in the place of the words that must not change.
pub struct Masked<'a> {
    original: &'a str,
    text: String,
    marks: Vec<Mark>,
}

impl<'a> Masked<'a> {
    pub fn new(original: &'a str) -> Self {
        let first = free_number(original);
        let mut masked = Self {
            original,
            text: String::with_capacity(original.len()),
            marks: Vec::new(),
        };
        let mut done = 0;
        for word in KEPT.find_iter(original) {
            masked.text.push_str(&original[done..word.start()]);
            let start = masked.text.len();
            let name = format!("X{}", first + masked.marks.len());
            masked.text.push_str(&name);
            masked.marks.push(Mark {
                place: start..masked.text.len(),
                name,
                word: word.range(),
            });
            done = word.end();
        }
        masked.text.push_str(&original[done..]);
        masked
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The part of the original that stands behind a part of the masked text.
    pub fn behind(&self, part: Range<usize>) -> Range<usize> {
        self.back(part.start, false)..self.back(part.end, true)
    }

    /// `is_end` decides what a place inside of a mark means.
    fn back(&self, place: usize, is_end: bool) -> usize {
        let before = self.marks.iter().rfind(|mark| mark.place.start < place);
        match before {
            None => place,
            Some(mark) if place < mark.place.end => {
                if is_end {
                    mark.word.end
                } else {
                    mark.word.start
                }
            }
            Some(mark) => place - mark.place.end + mark.word.end,
        }
    }

    /// The part of the masked text for a part of the original.
    pub fn cover(&self, part: &Range<usize>) -> Range<usize> {
        let place = |at: usize, is_end: bool| {
            let before = self.marks.iter().rfind(|mark| mark.word.start < at);
            match before {
                None => at,
                Some(mark) if at < mark.word.end => {
                    if is_end {
                        mark.place.end
                    } else {
                        mark.place.start
                    }
                }
                Some(mark) => at - mark.word.end + mark.place.end,
            }
        };
        place(part.start, false)..place(part.end, true)
    }

    /// Puts the words of a sentence back into its translation, and moves the
    /// ranges along. `None` when a mark was lost, came twice or was invented,
    /// or when the figures are not those of the original.
    pub fn restore(
        &self,
        sentence: &Range<usize>,
        translated: &str,
        ranges: &mut [Option<Range<usize>>],
    ) -> Option<String> {
        let inside =
            |mark: &&Mark| sentence.start <= mark.place.start && mark.place.end <= sentence.end;
        let mut places = Vec::new();
        for mark in self.marks.iter().filter(inside) {
            let mut found = places_of(translated, &mark.name);
            let (Some(place), None) = (found.next(), found.next()) else {
                return None;
            };
            places.push((
                place..place + mark.name.len(),
                &self.original[mark.word.clone()],
            ));
        }
        places.sort_by_key(|(place, _)| place.start);
        let mut text = String::with_capacity(translated.len());
        let mut done = 0;
        let mut moves = Vec::new();
        for (place, word) in places {
            text.push_str(&translated[done..place.start]);
            text.push_str(word);
            done = place.end;
            moves.push((place, text.len()));
        }
        text.push_str(&translated[done..]);
        let original = &self.original[self.behind(sentence.clone())];
        if figures(&text) != figures(original) {
            return None;
        }
        for range in ranges.iter_mut().flatten() {
            let start = moved(range.start, &moves, false);
            *range = start..moved(range.end, &moves, true);
        }
        Some(text)
    }
}

/// Where a place of the translation stands after the words came back.
fn moved(at: usize, moves: &[(Range<usize>, usize)], is_end: bool) -> usize {
    let inside = |mark: &Range<usize>| mark.start < at && at < mark.end;
    let at = match moves.iter().find(|(mark, _)| inside(mark)) {
        Some((mark, _)) if is_end => mark.end,
        Some((mark, _)) => mark.start,
        None => at,
    };
    match moves.iter().rfind(|(mark, _)| mark.end <= at) {
        Some((mark, end)) => at - mark.end + end,
        None => at,
    }
}

/// Whether a text is one mark and nothing else.
pub fn is_mark(text: &str) -> bool {
    let digits = text.strip_prefix('X').unwrap_or_default();
    !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit())
}

/// `X1` does not stand in `X12` or `AX1`.
pub fn places_of<'t>(text: &'t str, name: &'t str) -> impl Iterator<Item = usize> + 't {
    text.match_indices(name).filter_map(move |(at, _)| {
        let is_longer = text[at + name.len()..].starts_with(|sign: char| sign.is_ascii_digit());
        let is_inside = text[..at].ends_with(|sign: char| sign.is_ascii_alphanumeric());
        (!is_longer && !is_inside).then_some(at)
    })
}

/// A mail may say "X1" itself, and that must not be taken for a mark.
fn free_number(text: &str) -> usize {
    static OWN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"X(\d{1,6})").expect("the pattern was tested"));
    let numbers = OWN
        .captures_iter(text)
        .filter_map(|own| own[1].parse().ok());
    numbers.max().map_or(1, |most: usize| most + 1)
}

/// In any order, because "15. 1." may become "1/15", and without separators,
/// because "1.249,50" may become "1249.50".
fn figures(text: &str) -> Vec<u32> {
    let mut digits: Vec<u32> = text.chars().filter_map(|sign| sign.to_digit(10)).collect();
    digits.sort_unstable();
    digits
}
