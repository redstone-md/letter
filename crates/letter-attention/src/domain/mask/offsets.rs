//! A masked line that still knows which words of the mail it came from.

use std::ops::Range;

use regex::Regex;

#[derive(Default)]
pub(super) struct Masked {
    pub text: String,
    /// After every replaced piece: its end here and in the line before.
    ends: Vec<(usize, usize)>,
    /// The places after the first replacement, when neighbours were joined.
    joined: Vec<(usize, usize)>,
}

impl Masked {
    /// Adds what stands for the piece that ends at `source_end`.
    pub fn replace(&mut self, new: &str, source_end: usize) {
        self.text.push_str(new);
        self.ends.push((self.text.len(), source_end));
    }

    /// Puts one sign in the place of every match.
    pub fn collapse(mut self, pattern: &Regex, sign: char) -> Self {
        let mut text = String::with_capacity(self.text.len());
        let mut end = 0;
        for found in pattern.find_iter(&self.text) {
            text.push_str(&self.text[end..found.start()]);
            text.push(sign);
            end = found.end();
            self.joined.push((text.len(), end));
        }
        text.push_str(&self.text[end..]);
        self.text = text;
        self
    }

    /// Where a piece of the masked line stood in the line before. Pieces begin
    /// and end between two words, never within a replacement.
    pub fn places(&self, start: usize, end: usize) -> Range<usize> {
        let place = |at| before(&self.ends, before(&self.joined, at));
        place(start)..place(end)
    }
}

fn before(ends: &[(usize, usize)], at: usize) -> usize {
    let next = ends.partition_point(|(end, _)| *end <= at);
    match next.checked_sub(1).and_then(|last| ends.get(last)) {
        Some((end, source)) => source + (at - end),
        None => at,
    }
}
