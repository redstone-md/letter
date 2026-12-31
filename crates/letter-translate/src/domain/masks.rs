//! Words that must come back letter for letter. The engine once lost a zero of
//! an account number, so it only sees marks like X1 in their place.

use std::{collections::HashMap, ops::Range, sync::LazyLock};

use regex::Regex;

use super::{
    catalogue::LanguagePair,
    figures::are_same,
    kept::{Kind, kept_in},
};

/// The engine now and then writes a mark with the X of Cyrillic or Greek.
static MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[XХΧ](\d{1,9})").expect("the pattern was tested"));

struct Mark {
    kind: Kind,
    /// In the text with marks.
    place: Range<usize>,
    /// In the original text.
    word: Range<usize>,
    /// What the translation says there.
    text: String,
}

/// A paragraph with marks in the place of the words that must not change.
pub struct Masked {
    text: String,
    marks: Vec<Mark>,
    /// The number of the first mark.
    first: usize,
}

impl Masked {
    pub fn new(original: &str, pair: &LanguagePair) -> Self {
        let first = free_number(original);
        let mut masked = Self {
            text: String::with_capacity(original.len()),
            marks: Vec::new(),
            first,
        };
        let mut done = 0;
        for kept in kept_in(original, pair) {
            masked.text.push_str(&original[done..kept.range.start]);
            let start = masked.text.len();
            let name = format!("X{}", first + masked.marks.len());
            masked.text.push_str(&name);
            done = kept.range.end;
            masked.marks.push(Mark {
                kind: kept.kind,
                place: start..masked.text.len(),
                word: kept.range,
                text: kept.text,
            });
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
        match last(&self.marks, |mark| mark.place.start < place) {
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
        let place = |at: usize, is_end: bool| match last(&self.marks, |mark| mark.word.start < at) {
            None => at,
            Some(mark) if at < mark.word.end => {
                if is_end {
                    mark.place.end
                } else {
                    mark.place.start
                }
            }
            Some(mark) => at - mark.word.end + mark.place.end,
        };
        place(part.start, false)..place(part.end, true)
    }

    fn without_marks(&self, sentence: &Range<usize>, marks: Range<usize>) -> String {
        let mut plain = String::with_capacity(sentence.len());
        let mut done = sentence.start;
        for mark in &self.marks[marks] {
            plain.push_str(&self.text[done..mark.place.start]);
            done = mark.place.end;
        }
        plain.push_str(&self.text[done..sentence.end]);
        plain
    }

    /// Puts the words of a sentence back into its translation, and moves the
    /// ranges along. `None` when a mark was lost, came twice or was invented,
    /// when numbers or days changed places, or when the plain figures are
    /// not those of the original.
    pub fn restore(
        &self,
        sentence: &Range<usize>,
        translated: &str,
        ranges: &mut [Option<Range<usize>>],
    ) -> Option<String> {
        let start = |place| self.marks.partition_point(|mark| mark.place.start < place);
        let wanted = start(sentence.start)..start(sentence.end);
        let mut plain = String::with_capacity(translated.len());
        let mut done = 0;
        let mut is_new = vec![true; wanted.len()];
        let mut places = Vec::with_capacity(wanted.len());
        for found in MARK.captures_iter(translated) {
            let number: usize = found[1].parse().ok()?;
            // The mail has a lower one itself, which is checked as a figure.
            let Some(index) = number.checked_sub(self.first) else {
                continue;
            };
            let is_wanted = wanted.contains(&index);
            if !is_wanted || !std::mem::take(&mut is_new[index - wanted.start]) {
                return None;
            }
            let place = found.get(0)?.range();
            plain.push_str(&translated[done..place.start]);
            done = place.end;
            places.push((place, &self.marks[index]));
        }
        plain.push_str(&translated[done..]);
        let is_sound = places.len() == wanted.len()
            && [Kind::Number, Kind::Day].iter().all(|kind| {
                let of_kind = |mark: &&Mark| mark.kind == *kind;
                let before = self.marks[wanted.clone()].iter().filter(of_kind);
                let after = places.iter().map(|(_, mark)| *mark).filter(of_kind);
                before
                    .map(|mark| &mark.text)
                    .eq(after.map(|mark| &mark.text))
            });
        if !is_sound || !are_same(&self.without_marks(sentence, wanted), &plain) {
            return None;
        }
        let mut text = String::with_capacity(translated.len());
        let mut done = 0;
        let mut moves = Vec::new();
        for (place, mark) in places {
            text.push_str(&translated[done..place.start]);
            text.push_str(&mark.text);
            done = place.end;
            moves.push((place, text.len()));
        }
        text.push_str(&translated[done..]);
        for range in ranges.iter_mut().flatten() {
            let start = moved(range.start, &moves, false);
            *range = start..moved(range.end, &moves, true);
        }
        Some(text)
    }
}

/// The last of some sorted things that lie before a place.
fn last<T>(sorted: &[T], is_before: impl FnMut(&T) -> bool) -> Option<&T> {
    let next = sorted.partition_point(is_before);
    next.checked_sub(1).map(|index| &sorted[index])
}

/// Where a place of the translation stands after the words came back.
fn moved(at: usize, moves: &[(Range<usize>, usize)], is_end: bool) -> usize {
    let at = match last(moves, |(mark, _)| mark.start < at) {
        Some((mark, _)) if at < mark.end && is_end => mark.end,
        Some((mark, _)) if at < mark.end => mark.start,
        _ => at,
    };
    match last(moves, |(mark, _)| mark.end <= at) {
        Some((mark, end)) => at - mark.end + end,
        None => at,
    }
}

/// Whether a text is one mark and nothing else.
pub fn is_mark(text: &str) -> bool {
    let digits = text.strip_prefix('X').unwrap_or_default();
    !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit())
}

/// Where each mark stands in an answer of the engine, by its name.
pub fn places_of_marks(text: &str) -> HashMap<String, Range<usize>> {
    let marks = MARK.captures_iter(text);
    let marks = marks.filter_map(|mark| Some((format!("X{}", &mark[1]), mark.get(0)?.range())));
    marks.collect()
}

/// A mail may say "X1" itself, and that must not be taken for a mark.
fn free_number(text: &str) -> usize {
    static OWN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[XХΧ](\d{1,6})").expect("the pattern was tested"));
    let numbers = OWN
        .captures_iter(text)
        .filter_map(|own| own[1].parse().ok());
    numbers.max().map_or(1, |most: usize| most + 1)
}
