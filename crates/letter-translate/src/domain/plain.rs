//! Plain text as paragraphs: which lines belong together, and what stands
//! before them.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;

use super::order::Paragraph;

/// Quotation marks, the sign of a list, spaces.
static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\s>|]*(?:(?:[-*+•·–—]|\d{1,3}[.)]|[a-z]\))\s+)?")
        .expect("the pattern was tested")
});

/// Programs break lines somewhere between these widths. Shorter ones were
/// broken by the writer, longer ones not at all.
const WRAPPED: std::ops::RangeInclusive<usize> = 50..=100;

/// A plain text cut into pieces that can be translated one by one.
pub struct PlainText<'a> {
    text: &'a str,
    pieces: Vec<Range<usize>>,
}

impl<'a> PlainText<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut pieces: Vec<Range<usize>> = Vec::new();
        for block in blocks(text) {
            let widths = block.iter().map(|line| width(&text[line.clone()]));
            let widest = widths.max().unwrap_or_default();
            let mut before: Option<&Range<usize>> = None;
            for line in &block {
                let whole = &text[line.clone()];
                let words = BEFORE.find(whole).map_or(0, |found| found.end());
                let end = line.start + whole.trim_end().len();
                let start = (line.start + words).min(end);
                let goes_on = words == 0
                    && WRAPPED.contains(&widest)
                    && before.is_some_and(|before| is_full(&text[before.clone()], whole, widest));
                match pieces.last_mut() {
                    Some(last) if goes_on => last.end = end,
                    _ => pieces.push(start..end),
                }
                before = Some(line);
            }
        }
        pieces.retain(|piece| text[piece.clone()].contains(char::is_alphabetic));
        Self { text, pieces }
    }

    /// Where the pieces stand in the text.
    pub fn pieces(&self) -> &[Range<usize>] {
        &self.pieces
    }

    /// The bytes of a text stay where they are, so a place in the paragraph is
    /// one in the piece.
    pub fn paragraphs(&self) -> Vec<Paragraph> {
        let flat = |piece: &Range<usize>| Paragraph {
            text: self.text[piece.clone()].replace(['\n', '\r'], " "),
            links: Vec::new(),
        };
        self.pieces.iter().map(flat).collect()
    }

    /// The whole text with what was translated so far. A piece without a
    /// translation stays as it was.
    pub fn put(&self, translated: &[Option<String>]) -> PutText {
        let mut text = String::with_capacity(self.text.len());
        let mut moves = vec![(0, 0)];
        let mut done = 0;
        for (piece, words) in self.pieces.iter().zip(translated) {
            let Some(words) = words else { continue };
            text.push_str(&self.text[done..piece.start]);
            moves.push((piece.start, text.len()));
            text.push_str(words);
            moves.push((piece.end, text.len()));
            done = piece.end;
        }
        text.push_str(&self.text[done..]);
        PutText { text, moves }
    }
}

/// A plain text with translated pieces in it.
pub struct PutText {
    pub text: String,
    /// Places of the original with those of the translation, in order.
    moves: Vec<(usize, usize)>,
}

impl PutText {
    /// Where the line stands that began at a place of the original. A place
    /// inside of a piece becomes the end of that piece.
    pub fn place(&self, original: usize) -> usize {
        let next = self.moves.partition_point(|(from, _)| *from <= original);
        let (from, to) = self.moves[next - 1];
        let limit = self.moves.get(next).map_or(self.text.len(), |(_, to)| *to);
        (to + (original - from)).min(limit)
    }
}

/// Lines between empty ones, without their line ends.
fn blocks(text: &str) -> Vec<Vec<Range<usize>>> {
    let mut blocks = vec![Vec::new()];
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let range = start..start + line.trim_end_matches(['\n', '\r']).len();
        start += line.len();
        if line.trim().is_empty() {
            blocks.push(Vec::new());
        } else if let Some(block) = blocks.last_mut() {
            block.push(range);
        }
    }
    blocks
}

fn width(line: &str) -> usize {
    line.trim_end().chars().count()
}

/// Whether the first word of the next line had no room in the line before.
fn is_full(line: &str, next: &str, widest: usize) -> bool {
    let word = next.split_whitespace().next().unwrap_or_default();
    width(line) + 1 + width(word) > widest
}
