//! The words around a candidate, line by line.

use std::ops::Range;

/// So many bytes of a line are looked at on each side of a candidate.
const LINE: usize = 160;

pub(super) struct Around<'t> {
    /// On its line, before and behind it.
    pub before: &'t str,
    pub behind: &'t str,
    /// The nearest lines with words.
    pub above: &'t str,
    pub below: &'t str,
}

impl<'t> Around<'t> {
    pub fn of(text: &'t str, at: &Range<usize>) -> Self {
        let (head, tail) = (&text[..at.start], &text[at.end..]);
        let (earlier, before) = head.rsplit_once('\n').unwrap_or(("", head));
        let (behind, later) = tail.split_once('\n').unwrap_or((tail, ""));
        let has_words = |line: &&str| !line.trim().is_empty();
        Self {
            before: end_of(before),
            behind: start_of(behind),
            above: end_of(earlier.lines().rev().find(has_words).unwrap_or_default()),
            below: start_of(later.lines().find(has_words).unwrap_or_default()),
        }
    }

    pub fn is_alone(&self) -> bool {
        is_ornament(self.before) && is_ornament(self.behind)
    }
}

/// Nothing but spaces, stars, points and quotation marks.
pub(super) fn is_ornament(text: &str) -> bool {
    text.chars()
        .all(|sign| sign.is_whitespace() || "*.\"„“”«»".contains(sign))
}

/// The line of a candidate, and the ones above and below when it has nothing
/// else on its own.
pub(super) fn with_neighbours<'t>(text: &'t str, at: &Range<usize>) -> (&'t str, Vec<&'t str>) {
    let around = Around::of(text, at);
    let line = &text[at.start - around.before.len()..at.end + around.behind.len()];
    let neighbours = if around.is_alone() {
        vec![around.above, around.below]
    } else {
        Vec::new()
    };
    (line, neighbours)
}

fn end_of(line: &str) -> &str {
    &line[line.ceil_char_boundary(line.len().saturating_sub(LINE))..]
}

fn start_of(line: &str) -> &str {
    &line[..line.floor_char_boundary(LINE)]
}
