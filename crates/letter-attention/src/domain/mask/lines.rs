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
pub(super) struct Before {
    lines: VecDeque<(String, String)>,
}

impl Before {
    /// The mask of a sentence together with what it answers, and how it reads.
    /// "Action needed: / No" is not "Action needed: / Yes", and what follows a
    /// colon belongs to it as well.
    pub fn join(&mut self, mask: String, shape: String, is_short: bool) -> (String, String) {
        if !is_short {
            let is_announced = |(earlier, _): &(String, String)| earlier.ends_with(':');
            let label = self.lines.pop_back().filter(is_announced);
            self.lines.clear();
            self.lines.extend(label);
        }
        let mut joined = String::new();
        for (earlier, _) in &self.lines {
            joined.push_str(earlier);
            joined.push(JOINT);
        }
        joined.push_str(&mask);
        // A signature carries the last sentence as well, which has a line of
        // its own already.
        let answered = self.lines.back().filter(|(it, _)| it.ends_with([':', '?']));
        let read = match answered {
            Some((_, earlier)) => format!("{earlier} {shape}"),
            None => shape.clone(),
        };
        if !is_short {
            self.lines.clear();
        } else if self.lines.len() == MOST_BEFORE {
            self.lines.pop_front();
        }
        self.lines.push_back((mask, shape));
        (joined, read)
    }
}
