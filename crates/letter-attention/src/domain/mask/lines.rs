//! What a short line belongs to.

use std::collections::VecDeque;

/// Between a sentence and the ones it belongs to.
const JOINT: char = '\u{1}';
/// Short lines before a short one that it carries. All of them would make every
/// table with one more row a new text; one alone lets the answers of a table
/// change their places.
const MOST_BEFORE: usize = 6;

/// The last sentence that speaks for itself and the short ones after it.
#[derive(Default)]
pub(super) struct Before<'t> {
    lines: VecDeque<(String, &'t str)>,
}

impl<'t> Before<'t> {
    /// The mask and the words of a sentence together with what it answers.
    /// "Action needed: / No" is not "Action needed: / Yes", and what follows a
    /// colon belongs to it as well.
    pub fn join(&mut self, mask: String, words: &'t str, is_short: bool) -> (String, String) {
        if !is_short {
            let is_announced = |(earlier, _): &(String, &str)| earlier.ends_with(':');
            let label = self.lines.pop_back().filter(is_announced);
            self.lines.clear();
            self.lines.extend(label);
        }
        let mut joined = String::new();
        let mut in_context = String::new();
        for (earlier, its_words) in &self.lines {
            joined.push_str(earlier);
            joined.push(JOINT);
            in_context.push_str(its_words);
            in_context.push(' ');
        }
        joined.push_str(&mask);
        in_context.push_str(words);
        if !is_short {
            self.lines.clear();
        } else if self.lines.len() == MOST_BEFORE {
            self.lines.pop_front();
        }
        self.lines.push_back((mask, words));
        (joined, in_context)
    }
}
