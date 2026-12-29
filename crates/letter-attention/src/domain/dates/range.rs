//! "From 8:00 to 22:00", "from Monday to Thursday": when somebody is there.

use super::{
    Lead, Meaning, Reader,
    absolute::{Shape, small},
    time,
};
use crate::domain::demand::{Span, Topic};

/// A range is this many words away from its first time at most: "9 a.m. to".
const LONGEST_TIME: usize = 3;

impl Reader<'_> {
    /// Whether the words are one end of opening hours. A day with a date says
    /// more than that, so it is never one.
    pub(super) fn is_in_range(&self, lead: Lead, meaning: Meaning, words: Span) -> bool {
        let is_loose = match meaning {
            Meaning::Span(_) => false,
            Meaning::Moment { is_exact, .. } => !is_exact,
            Meaning::Day(day) => day.shape == Shape::Spoken,
        };
        is_loose
            && match lead {
                Lead::By => self.follows_a_beginning(words.first),
                Lead::Ends => self.leads_to_an_end(words),
                Lead::None => false,
            }
    }

    /// "8:00" or "Monday" directly before "to".
    fn follows_a_beginning(&self, by: usize) -> bool {
        let text = self.hits.text;
        (1..=LONGEST_TIME)
            .filter_map(|back| by.checked_sub(back))
            .any(|at| {
                let time = time::time_at(text, self.words, at, true).map(|(_, end)| end);
                let day = self.days.weekday(at).map(|(_, end)| end);
                time == Some(by) || day == Some(by)
            })
            || self.is_first_hour(by)
    }

    /// The bare "8" of "from 8 to 14 o'clock".
    fn is_first_hour(&self, by: usize) -> bool {
        let text = self.hits.text;
        let Some(at) = by.checked_sub(1) else {
            return false;
        };
        let is_hour = text.word(at).and_then(|word| small(word, 24)).is_some();
        let before = at.checked_sub(1);
        let is_led = before.and_then(|before| text.word(before));
        let is_led = is_led
            .is_some_and(|word| self.words.at.has(word) || self.words.loose.has(word))
            || before.is_some_and(|before| self.marks.ending(Topic::Ends, before).is_some());
        is_hour && is_led
    }

    /// "to Thursday" directly after "from Monday".
    fn leads_to_an_end(&self, from: Span) -> bool {
        let by = from.last + 1;
        self.marks
            .starting(Topic::By, by)
            .is_some_and(|last| self.days.weekday(last + 1).is_some())
    }
}
