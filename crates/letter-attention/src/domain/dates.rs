//! Dates and spans next to a demand or a consequence.

mod absolute;
mod accept;
mod ahead;
mod clock;
mod judge;
mod marks;
mod moments;
mod range;
mod relative;
mod spans;
mod spoken;
mod time;
mod weekdays;

use chrono::{DateTime, Utc};

use self::{
    absolute::{Day, DayReader},
    accept::Context,
    marks::Marks,
    relative::Amount,
};
use super::demand::{Entries, Hits, Span, Topic, Vocabulary, Words};
use crate::model::deadline::DeadlineBasis;

pub use clock::Clock;

/// A deadline without its sentence.
#[derive(Debug, Clone, Copy)]
pub struct Found {
    pub words: Span,
    pub at: Option<DateTime<Utc>>,
    pub other_reading: Option<DateTime<Utc>>,
    pub basis: DeadlineBasis,
    pub is_uncertain: bool,
    /// The day on which the sender changes something: "discontinued as of today".
    is_start: bool,
}

/// What a date is, before it is known whether it belongs to a demand.
#[derive(Debug, Clone, Copy)]
enum Meaning {
    Span(Amount),
    Moment {
        at: Option<DateTime<Utc>>,
        other: Option<DateTime<Utc>>,
        /// The day and time are certain whenever the mail arrived.
        is_exact: bool,
    },
    Day(Day),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lead {
    By,
    Ends,
    None,
}

/// Every word about time in one text. To find them takes longer than anything
/// else in the reading of a mail, so it is done once.
pub struct Times {
    marks: Marks,
    all: Vec<(Lead, Meaning, Span)>,
}

impl Times {
    /// Only the text of `hits` counts here.
    pub fn read(hits: &Hits<'_>, clock: &Clock) -> Self {
        let marks = Marks::find(hits.lexicon, hits.text);
        let mut all = Vec::new();
        Reader::new(hits, clock, &marks).each(|lead, meaning, words| {
            all.push((lead, meaning, words));
        });
        Self { marks, all }
    }

    /// The deadlines. Every one of them stands next to a loss, a demand or a
    /// request of `hits`; other dates are left out.
    pub fn deadlines(&self, hits: &Hits<'_>, clock: &Clock) -> Vec<Found> {
        Reader::new(hits, clock, &self.marks).judge_all(&self.all)
    }
}

struct Reader<'a> {
    hits: &'a Hits<'a>,
    clock: &'a Clock,
    words: &'a Vocabulary,
    marks: &'a Marks,
    days: DayReader<'a>,
}

impl<'a> Reader<'a> {
    fn new(hits: &'a Hits<'a>, clock: &'a Clock, marks: &'a Marks) -> Self {
        let words = &hits.lexicon.vocabulary;
        Self {
            hits,
            clock,
            words,
            marks,
            days: DayReader {
                text: hits.text,
                words,
                marks,
                clock,
                order: hits.text.date_order(),
            },
        }
    }

    /// Every word about time, from left to right.
    fn each(&self, mut visit: impl FnMut(Lead, Meaning, Span)) {
        for index in 0..self.hits.text.sentences() {
            let sentence = self.hits.text.sentence(index);
            let mut at = sentence.start;
            let mut passed = usize::MAX;
            while at < sentence.end {
                let Some((lead, meaning, words)) = self.read(at, sentence.end) else {
                    at += 1;
                    continue;
                };
                // "Tomorrow evening" is one time and not also this evening.
                let is_part = at == passed && lead == Lead::None && self.is_today(&meaning);
                at = words.last + 1;
                passed = at;
                if !is_part {
                    visit(lead, meaning, words);
                }
            }
        }
    }

    fn judge_all(&self, times: &[(Lead, Meaning, Span)]) -> Vec<Found> {
        let context = Context::new(self.hits);
        let times = times.iter();
        let mut found: Vec<_> = times
            .filter_map(|(lead, meaning, words)| self.judge(&context, *lead, *meaning, *words))
            .collect();
        let now = self.hits.lexicon.find(Topic::Now, self.hits.text);
        found.extend(
            now.into_iter()
                .filter(|words| context.belongs_to_sentence(*words))
                .filter(|words| !self.names_a_day(words.last + 1))
                .map(|words| Found {
                    words,
                    at: self.clock.from.filter(|_| !context.is_if_not_you(words)),
                    other_reading: None,
                    basis: DeadlineBasis::AtOnce,
                    is_uncertain: self.clock.is_uncertain,
                    is_start: self.is_start_at_once(&context, words),
                }),
        );
        self.without_starts(found)
    }

    /// "Effective immediately".
    fn is_start_at_once(&self, context: &Context<'_>, words: Span) -> bool {
        self.lead(Topic::Ends, words.first).is_some() && !context.is_asked_beside(words)
    }

    /// "Discontinued as of today. You have at least 30 days to keep your files":
    /// the days that are granted count, and not the day of the change.
    fn without_starts(&self, mut found: Vec<Found>) -> Vec<Found> {
        let granted = self.hits.lexicon.find(Topic::Granted, self.hits.text);
        let is_granted = found.iter().any(|found| {
            matches!(found.basis, DeadlineBasis::Within { .. })
                && granted.iter().any(|words| words.overlaps(found.words))
        });
        found.retain(|found| !(is_granted && found.is_start));
        found
    }

    fn is_today(&self, meaning: &Meaning) -> bool {
        matches!(meaning, Meaning::Day(day) if day.date == self.clock.today())
    }

    /// "At once tomorrow morning": the day behind the words is the one meant.
    fn names_a_day(&self, at: usize) -> bool {
        let day = self.day(at, Lead::None).map(|(meaning, _)| meaning);
        day.is_some_and(|day| match day {
            Meaning::Day(day) => day.date > self.clock.today(),
            Meaning::Moment { at, .. } => at > self.clock.from,
            Meaning::Span(_) => false,
        })
    }

    /// Reads whatever stands for a time at word `at`.
    fn read(&self, at: usize, end: usize) -> Option<(Lead, Meaning, Span)> {
        let by = self.lead(Topic::By, at);
        let lead = match (by, self.lead(Topic::Ends, at)) {
            (Some(_), _) => Lead::By,
            (None, Some(_)) => Lead::Ends,
            (None, None) => Lead::None,
        };
        let (meaning, next) = self
            .span(at, by)
            .or_else(|| self.moment(at, by))
            .or_else(|| self.day(at, lead))?;
        let next = next.min(end);
        let (lead, next) = match self.by_behind(at, next).filter(|_| lead == Lead::None) {
            Some(next) => (Lead::By, next),
            None if lead == Lead::None && self.is_bound_inside(at) => (Lead::By, next),
            None => (lead, next),
        };
        let words = Span {
            first: by.or(self.lead(Topic::Within, at)).unwrap_or(at),
            last: next.checked_sub(1)?.max(at),
        };
        Some((lead, meaning, words))
    }

    /// The first word of a phrase of `topic` that leads to word `at`; at the
    /// beginning of a line also the label above it.
    fn lead(&self, topic: Topic, at: usize) -> Option<usize> {
        let text = self.hits.text;
        let mut before = at;
        for _ in 0..4 {
            before = before.checked_sub(1)?;
            if let Some(first) = self.marks.ending(topic, before) {
                let is_same = text.tokens()[first].sentence == text.tokens()[at].sentence;
                let is_label = before - first > 0;
                return (is_same || is_label).then_some(first);
            }
            let word = text.word(before)?;
            let is_passed = matches!(word, "," | ":" | "-" | ".") || self.words.this.has(word);
            if !is_passed {
                return None;
            }
        }
        None
    }

    /// "Péntekig", "15 Ocak'a kadar": the word for "by" stands behind the date
    /// or is the end of its last word. Returns the word after it.
    fn by_behind(&self, first: usize, next: usize) -> Option<usize> {
        if let Some(last) = self.marks.starting(Topic::ByAfter, next) {
            return Some(last + 1);
        }
        // "01.15-ig": the ending behind a number is a word of its own.
        let behind = self.hits.text.word(next);
        if behind.is_some_and(|word| self.words.by_endings.has_whole(word)) {
            return Some(next + 1);
        }
        let is_end = |at| {
            let word = self.hits.text.word(at);
            word.is_some_and(|word| self.words.by_endings.is_end_of(word))
        };
        (first..next).any(is_end).then_some(next)
    }

    /// Whether the word before `at` stands in this list of its own language.
    fn is_own_lead(&self, at: usize, list: fn(&Words) -> &Entries) -> bool {
        let text = self.hits.text;
        let before = at.checked_sub(1);
        before.is_some_and(|before| self.hits.lexicon.is_own(text, before, list))
    }
}
