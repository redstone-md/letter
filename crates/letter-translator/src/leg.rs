//! One sentence through one engine.

use std::ops::Range;

use fxtranslate::{engine::Engine, segment::MAX_SOURCE_TOKENS};

use crate::bytes::repair;

/// The share of a word that must come from a range to belong to it.
const MOST: f32 = 0.5;
/// How the engine writes a space.
const SPACE: char = '\u{2581}';

/// Moves the ranges along. `None` when none of the words come from there.
pub fn translate(engine: &Engine, text: &str, ranges: &mut [Option<Range<usize>>]) -> String {
    let mut whole = String::with_capacity(text.len());
    let mut moved: Vec<Option<Range<usize>>> = vec![None; ranges.len()];
    for part in parts(engine, text) {
        if !whole.is_empty() {
            whole.push(' ');
        }
        let start = whole.len();
        let mut inside: Vec<_> = ranges.iter().map(|range| within(range, &part)).collect();
        let words = if inside.iter().any(Option::is_some) {
            aligned(engine, &text[part], &mut inside)
        } else {
            engine.translate(&text[part])
        };
        whole.push_str(&repair(&words, &mut inside));
        for (range, place) in moved.iter_mut().zip(inside) {
            let Some(place) = place else { continue };
            let from = range
                .as_ref()
                .map_or(start + place.start, |range| range.start);
            *range = Some(from..start + place.end);
        }
    }
    ranges.clone_from_slice(&moved);
    whole
}

fn within(range: &Option<Range<usize>>, part: &Range<usize>) -> Option<Range<usize>> {
    let range = range.as_ref()?;
    let (start, end) = (range.start.max(part.start), range.end.min(part.end));
    (start < end).then(|| start - part.start..end - part.start)
}

/// The engine drops what is beyond its window, so a long sentence is cut at a
/// comma, else at a space.
fn parts(engine: &Engine, text: &str) -> Vec<Range<usize>> {
    let fits = |part: &str| engine.src_ids(part).len() < MAX_SOURCE_TOKENS;
    let mut parts = Vec::new();
    let mut waiting = vec![(0, text.len())];
    while let Some((start, end)) = waiting.pop() {
        let words = &text[start..end];
        let cut = if fits(words) { None } else { cut(words) };
        match cut {
            None => parts.push(start..end),
            Some(cut) => {
                waiting.push((start + cut + 1, end));
                waiting.push((start, start + cut));
            }
        }
    }
    parts
}

/// The space nearest to the middle, one after a comma first.
fn cut(text: &str) -> Option<usize> {
    let middle = text.len() / 2;
    let inner = |at: &usize| !text[..*at].trim().is_empty() && !text[at + 1..].trim().is_empty();
    let nearest = |places: &mut dyn Iterator<Item = usize>| {
        places.filter(inner).min_by_key(|at| at.abs_diff(middle))
    };
    let after_comma = text.match_indices([',', ';', ':']).map(|(at, _)| at + 1);
    let quarter = text.len() / 4;
    nearest(
        &mut after_comma.filter(|at| text[*at..].starts_with(' ') && at.abs_diff(middle) < quarter),
    )
    .or_else(|| nearest(&mut text.match_indices(' ').map(|(at, _)| at)))
}

fn aligned(engine: &Engine, text: &str, ranges: &mut [Option<Range<usize>>]) -> String {
    let found = engine.translate_aligned(text);
    let source = Units::new(text);
    let target = Units::new(&found.target_text);
    // The engine writes each space as a sign of its own, puts one before the
    // first word and tidies up. Only when the rest has the same length do the
    // places agree.
    let ahead = usize::from(found.source_normalized.starts_with(SPACE));
    let is_same = found.source_normalized.encode_utf16().count() == source.count() + ahead;
    for range in ranges {
        let Some(old) = range.take().filter(|_| is_same) else {
            continue;
        };
        let old = source.unit(old.start) + ahead..source.unit(old.end) + ahead;
        let (mut start, mut end) = (usize::MAX, 0);
        for (token, shares) in found.target_tokens.iter().zip(&found.alignments) {
            if token.begin == token.end {
                continue;
            }
            let sources = found.source_tokens.iter().zip(shares);
            let from_range = sources.filter(|(from, _)| {
                from.begin < from.end && from.begin < old.end && from.end > old.start
            });
            if from_range.map(|(_, share)| share).sum::<f32>() > MOST {
                start = start.min(target.byte(token.begin));
                end = end.max(target.byte(token.end));
            }
        }
        if start < end {
            let words = &found.target_text[start..end];
            let begin = end - words.trim_start().len();
            let end = start + words.trim_end().len();
            *range = Some(begin..end).filter(|range| range.start < range.end);
        }
    }
    found.target_text
}

/// The engine counts letters as UTF-16: the byte at which each unit begins.
struct Units(Vec<usize>);

impl Units {
    fn new(text: &str) -> Self {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        for (at, sign) in text.char_indices() {
            bytes.extend(std::iter::repeat_n(at, sign.len_utf16()));
        }
        bytes.push(text.len());
        Self(bytes)
    }

    fn count(&self) -> usize {
        self.0.len() - 1
    }

    fn byte(&self, unit: usize) -> usize {
        self.0[unit.min(self.count())]
    }

    fn unit(&self, byte: usize) -> usize {
        self.0.partition_point(|at| *at < byte)
    }
}
