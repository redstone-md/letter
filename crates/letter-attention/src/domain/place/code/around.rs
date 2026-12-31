//! The words around a candidate, line by line.

use std::ops::Range;

use crate::domain::wording::{Part, Text};

/// So many bytes of a line are looked at on each side of a candidate.
const LINE: usize = 160;

pub(super) struct Around<'t> {
    /// On its line, before and behind it.
    pub before: Part<'t>,
    pub behind: Part<'t>,
    /// The nearest lines with words.
    pub above: Part<'t>,
    pub below: Part<'t>,
}

impl<'t> Around<'t> {
    pub fn of(text: &'t Text<'_>, at: &Range<usize>) -> Self {
        let (before, behind) = (
            text.part(0..at.start),
            text.part(at.end..text.as_str().len()),
        );
        Self {
            before: end_of(last_line(before)),
            behind: start_of(first_line(behind)),
            above: end_of(line_above(before)),
            below: start_of(line_below(behind)),
        }
    }

    pub fn is_alone(&self) -> bool {
        is_ornament(self.before.as_str()) && is_ornament(self.behind.as_str())
    }
}

/// Nothing but spaces, stars, points and quotation marks.
pub(super) fn is_ornament(text: &str) -> bool {
    text.chars()
        .all(|sign| sign.is_whitespace() || "*.\"„“”«»".contains(sign))
}

/// The line of a candidate, and the ones above and below when it has nothing
/// else on its own.
pub(super) fn with_neighbours<'t>(
    text: &'t Text<'_>,
    at: &Range<usize>,
) -> (Part<'t>, Vec<Part<'t>>) {
    let around = Around::of(text, at);
    let line = text.part(around.before.start()..around.behind.end());
    let neighbours = if around.is_alone() {
        vec![around.above, around.below]
    } else {
        Vec::new()
    };
    (line, neighbours)
}

fn last_line(text: Part<'_>) -> Part<'_> {
    let from = text.as_str().rfind('\n').map_or(0, |end| end + 1);
    text.part(text.start() + from..text.end())
}

fn first_line(text: Part<'_>) -> Part<'_> {
    let line = text.as_str().split('\n').next().unwrap_or_default();
    text.part(text.start()..text.start() + line.len())
}

/// The last line with words that ends before the last one, or nothing.
fn line_above(text: Part<'_>) -> Part<'_> {
    let mut rest = last_line(text);
    while rest.start() > text.start() {
        rest = last_line(text.part(text.start()..rest.start() - 1));
        if has_words(rest) {
            return rest;
        }
    }
    text.part(text.start()..text.start())
}

fn line_below(text: Part<'_>) -> Part<'_> {
    let mut rest = first_line(text);
    while rest.end() < text.end() {
        rest = first_line(text.part(rest.end() + 1..text.end()));
        if has_words(rest) {
            return rest;
        }
    }
    text.part(text.end()..text.end())
}

fn has_words(line: Part<'_>) -> bool {
    !line.as_str().trim().is_empty()
}

fn end_of(line: Part<'_>) -> Part<'_> {
    let words = line.as_str();
    let from = words.ceil_char_boundary(words.len().saturating_sub(LINE));
    line.part(line.start() + from..line.end())
}

fn start_of(line: Part<'_>) -> Part<'_> {
    line.part(line.start()..line.start() + line.as_str().floor_char_boundary(LINE))
}
