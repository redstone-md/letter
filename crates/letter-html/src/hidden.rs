//! Words that a page hides although the rules read them.

use std::ops::Range;

use crate::phrase::Phrase;

/// A phrase counts how often its words stood before, in the text that the rules
/// read. That text knows few tricks to hide words, so the count goes over the
/// hidden words too.
#[derive(Default)]
pub(crate) struct Hidden {
    /// Where they stood in the text that is shown.
    words: Vec<(usize, String)>,
}

impl Hidden {
    pub fn add(&mut self, at: usize, words: &str) {
        self.words.push((at, words.to_owned()));
    }

    /// Where phrases stand in the text that is shown; an empty range for one
    /// that is not there.
    pub fn places<'a>(
        &self,
        shown: &str,
        phrases: impl Iterator<Item = &'a Phrase>,
    ) -> Vec<Range<usize>> {
        let whole = self.woven_into(shown);
        phrases
            .map(|phrase| {
                let place = phrase.find(&whole).map(|range| self.outside(&range));
                let place = place.filter(|range| !range.is_empty());
                // The same words may be hidden first and then shown.
                place.or_else(|| phrase.find(shown)).unwrap_or_default()
            })
            .collect()
    }

    fn woven_into(&self, shown: &str) -> String {
        let mut whole = String::with_capacity(shown.len());
        let mut read = 0;
        for (at, words) in &self.words {
            whole.push_str(&shown[read..*at]);
            whole.push_str(words);
            read = *at;
        }
        whole + &shown[read..]
    }

    /// What is left of a range of the whole text in the text that is shown.
    fn outside(&self, range: &Range<usize>) -> Range<usize> {
        let shown = |place: usize| {
            let mut left = place;
            for (at, words) in &self.words {
                if left <= *at {
                    break;
                }
                left = (*at).max(left.saturating_sub(words.len()));
            }
            left
        };
        shown(range.start)..shown(range.end)
    }
}
