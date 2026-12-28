use letter_core::Gap;

/// Fits every honest header; longer ones are cut and reported.
pub(super) const MAX_LINE: usize = 16 * 1024;

/// Text of one displayed version that is kept for the rules (specification
/// 5.2). What lies beyond is reported as not read.
pub(super) const MAX_TEXT: usize = 512 * 1024;

/// Collects what is taken over from a message, and what was left behind.
#[derive(Debug, Default)]
pub(super) struct Reading {
    gaps: Vec<Gap>,
}

impl Reading {
    /// Notes a part that was not read, once.
    pub fn miss(&mut self, gap: Gap) {
        if !self.gaps.contains(&gap) {
            self.gaps.push(gap);
        }
    }

    pub fn take<T>(&mut self, items: impl IntoIterator<Item = T>, limit: usize) -> Vec<T> {
        let mut items = items.into_iter();
        let kept = items.by_ref().take(limit).collect();
        if items.next().is_some() {
            self.miss(Gap::TooLarge);
        }
        kept
    }

    /// The beginning of a text, up to `limit` bytes.
    pub fn cut(&mut self, mut text: String, limit: usize) -> String {
        if text.len() > limit {
            text.truncate(text.floor_char_boundary(limit));
            self.miss(Gap::TooLarge);
        }
        text
    }

    pub fn into_gaps(self) -> Vec<Gap> {
        self.gaps
    }
}
