//! Where the words about time stand, by their first and last word.

use std::collections::HashMap;

use crate::domain::demand::{Lexicon, Text, Topic};

const TOPICS: [Topic; 12] = [
    Topic::Within,
    Topic::Left,
    Topic::By,
    Topic::ByAfter,
    Topic::Ends,
    Topic::Today,
    Topic::Tomorrow,
    Topic::AfterTomorrow,
    Topic::DayEnd,
    Topic::WeekEnd,
    Topic::MonthEnd,
    Topic::YearEnd,
];

pub struct Marks {
    starts: HashMap<(Topic, usize), usize>,
    ends: HashMap<(Topic, usize), usize>,
}

impl Marks {
    pub fn find(lexicon: &Lexicon, text: &Text) -> Self {
        let mut starts = HashMap::new();
        let mut ends = HashMap::new();
        for topic in TOPICS {
            for span in lexicon.find(topic, text) {
                starts.insert((topic, span.first), span.last);
                ends.insert((topic, span.last), span.first);
            }
        }
        Self { starts, ends }
    }

    /// The last word of the phrase that begins at `first`.
    pub fn starting(&self, topic: Topic, first: usize) -> Option<usize> {
        self.starts.get(&(topic, first)).copied()
    }

    /// The first word of the phrase that ends at `last`.
    pub fn ending(&self, topic: Topic, last: usize) -> Option<usize> {
        self.ends.get(&(topic, last)).copied()
    }
}
