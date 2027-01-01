use std::ops::Range;

/// A text with other words in some places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mended {
    pub text: String,
    /// Where words changed in the text as it was, and how long they are now.
    edits: Vec<(Range<usize>, usize)>,
    /// The changed words as they were.
    came: Vec<String>,
}

impl Mended {
    /// `words` in the order of the text and apart from each other.
    pub(super) fn new(text: &str, words: Vec<(Range<usize>, String)>) -> Self {
        let mut mended = String::with_capacity(text.len() + words.len() * 4);
        let mut edits = Vec::with_capacity(words.len());
        let mut came = Vec::with_capacity(words.len());
        let mut from = 0;
        for (range, word) in words {
            mended.push_str(&text[from..range.start]);
            mended.push_str(&word);
            from = range.end;
            came.push(text[range.clone()].to_owned());
            edits.push((range, word.len()));
        }
        mended.push_str(&text[from..]);
        Self {
            text: mended,
            edits,
            came,
        }
    }

    /// How many words changed.
    pub fn count(&self) -> usize {
        self.edits.len()
    }

    /// Where the changed words are now, and what stood there.
    pub fn words(&self) -> impl Iterator<Item = (Range<usize>, &str)> {
        let (mut before, mut now) = (0, 0);
        self.edits.iter().zip(&self.came).map(move |(edit, came)| {
            let (range, length) = edit;
            let start = now + range.start - before;
            (before, now) = (range.end, start + length);
            (start..now, came.as_str())
        })
    }

    /// Where a place of the old text is now. A place inside a changed word
    /// moves to its end.
    pub fn place(&self, old: usize) -> usize {
        let (mut before, mut now) = (0, 0);
        for (range, length) in &self.edits {
            if old <= range.start {
                break;
            }
            now += range.start - before + length;
            before = range.end;
            if old < range.end {
                return now;
            }
        }
        now + old - before
    }

    pub fn range(&self, old: &Range<usize>) -> Range<usize> {
        self.place(old.start)..self.place(old.end)
    }
}
