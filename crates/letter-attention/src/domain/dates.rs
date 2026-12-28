//! Dates and spans next to a demand or a consequence.

mod absolute;
mod accept;
mod ahead;
mod clock;
mod judge;
mod marks;
mod relative;
mod spoken;
mod time;

use chrono::{DateTime, Utc};

use self::{
    absolute::{Day, DayReader, Shape},
    accept::Context,
    marks::Marks,
    relative::{Amount, Unit},
};
use super::demand::{Hits, Span, Topic, Vocabulary};
use crate::model::deadline::DeadlineBasis;

pub use ahead::days_ahead;
pub use clock::Clock;
use clock::Time;

/// A deadline without its sentence.
#[derive(Debug, Clone, Copy)]
pub struct Found {
    pub words: Span,
    pub at: Option<DateTime<Utc>>,
    pub other_reading: Option<DateTime<Utc>>,
    pub basis: DeadlineBasis,
    pub is_uncertain: bool,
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

/// Finds the deadlines of one text. Every one of them stands next to a loss,
/// a demand or a request of `hits`; other dates are left out.
pub fn deadlines(hits: &Hits<'_>, clock: &Clock, month_may_lead: bool) -> Vec<Found> {
    let marks = Marks::find(hits.lexicon, hits.text);
    Reader::new(hits, clock, month_may_lead, &marks).read_all()
}

struct Reader<'a> {
    hits: &'a Hits<'a>,
    clock: &'a Clock,
    words: &'a Vocabulary,
    marks: &'a Marks,
    days: DayReader<'a>,
}

impl<'a> Reader<'a> {
    fn new(hits: &'a Hits<'a>, clock: &'a Clock, month_may_lead: bool, marks: &'a Marks) -> Self {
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
                month_may_lead,
            },
        }
    }

    /// Every word about time, from left to right.
    fn each(&self, mut visit: impl FnMut(Lead, Meaning, Span)) {
        for index in 0..self.hits.text.sentences() {
            let sentence = self.hits.text.sentence(index);
            let mut at = sentence.start;
            while at < sentence.end {
                let Some((lead, meaning, words)) = self.read(at, sentence.end) else {
                    at += 1;
                    continue;
                };
                at = words.last + 1;
                visit(lead, meaning, words);
            }
        }
    }

    fn read_all(&self) -> Vec<Found> {
        let context = Context::new(self.hits);
        let mut found = Vec::new();
        self.each(|lead, meaning, words| {
            found.extend(self.judge(&context, lead, meaning, words));
        });
        let now = self.hits.lexicon.find(Topic::Now, self.hits.text);
        found.extend(
            now.into_iter()
                .filter(|words| context.belongs_to_sentence(*words))
                .map(|words| Found {
                    words,
                    at: self.clock.from,
                    other_reading: None,
                    basis: DeadlineBasis::AtOnce,
                    is_uncertain: self.clock.is_uncertain,
                }),
        );
        found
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
            .or_else(|| self.moment(at, by.is_some()))
            .or_else(|| self.day(at, lead))?;
        let next = next.min(end);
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

    fn span(&self, at: usize, by: Option<usize>) -> Option<(Meaning, usize)> {
        let text = self.hits.text;
        let (amount, next) = relative::amount(text, self.words, at)?;
        let within = self.lead(Topic::Within, at);
        let left = self.marks.starting(Topic::Left, next);
        if within.is_none() && left.is_none() && by.is_none() {
            return None;
        }
        let lead = text.word(at.checked_sub(1)?);
        // "Overdue by 30 days" and "for 30 days" are no deadlines.
        if within.is_none() && matches!(lead, Some("by" | "на" | "na")) {
            return None;
        }
        if text.word(next).is_some_and(|word| self.words.ago.has(word)) {
            return None;
        }
        // "500 Kč za hodinu" is a price, "do týdne" is a span.
        if amount.is_implied && (within.is_none() || matches!(lead, Some("за" | "za" | "po"))) {
            return None;
        }
        let is_clock = amount.unit == Unit::Hour && amount.count < 24 && !amount.is_implied;
        if is_clock && by.is_some() {
            let (time, _) = time::time_at(text, self.words, at, true)?;
            let on_clock = self.clock.next_time(time);
            // "до 18 часов" is the time. In Czech "do 12 hodin" is both.
            let counted = within.and_then(|_| self.clock.after(amount));
            let counted = counted.filter(|_| lead.is_some_and(str::is_ascii));
            let (at, other) = match (on_clock, counted) {
                (Some(one), Some(two)) if one != two => (Some(one.min(two)), Some(one.max(two))),
                (one, _) => (one, None),
            };
            let is_exact = false;
            return Some((
                Meaning::Moment {
                    at,
                    other,
                    is_exact,
                },
                next,
            ));
        }
        let end = left.map_or(next, |last| last + 1);
        Some((Meaning::Span(amount), end))
    }

    /// "by 17:00", "до 12:00 5 января"
    fn moment(&self, at: usize, is_expected: bool) -> Option<(Meaning, usize)> {
        let text = self.hits.text;
        let is_after = at
            .checked_sub(1)
            .and_then(|before| text.word(before))
            .is_some_and(|word| self.words.at.has(word));
        // "до 15.01" is a day.
        let is_day = is_expected && self.days.read(at).is_some();
        let (time, next) =
            time::time_at(text, self.words, at, (is_expected || is_after) && !is_day)?;
        let mut day_at = next;
        while day_at < next + 2
            && text
                .word(day_at)
                .is_some_and(|word| word == "," || self.words.this.has(word))
        {
            day_at += 1;
        }
        if let Some((day, end)) = self.days.read(day_at) {
            return Some((self.at_time(day, time), end));
        }
        let next_time = Meaning::Moment {
            at: self.clock.next_time(time),
            other: None,
            is_exact: false,
        };
        is_expected.then_some((next_time, next))
    }

    fn at_time(&self, day: Day, time: Time) -> Meaning {
        let moment = |date: Option<_>| date.and_then(|date| self.clock.at(date, time));
        let (mut at, mut other) = (moment(day.date), moment(day.other));
        // On Monday at ten, "Monday, 9:00" is the next one.
        if day.shape == Shape::Spoken && other.is_some() && at < self.clock.from {
            at = other.take();
        }
        Meaning::Moment {
            at,
            other,
            is_exact: day.shape != Shape::Spoken,
        }
    }

    /// A day, with the time that may follow it.
    fn day(&self, at: usize, lead: Lead) -> Option<(Meaning, usize)> {
        let text = self.hits.text;
        let (day, next) = self.days.read(at)?;
        if day.shape == Shape::Weak && lead == Lead::None {
            return None;
        }
        let mut time_at = next;
        while time_at < next + 3
            && text
                .word(time_at)
                .is_some_and(|word| word == "," || self.words.at.has(word))
        {
            time_at += 1;
        }
        let Some((time, end)) = time::time_at(text, self.words, time_at, time_at > next) else {
            return Some((Meaning::Day(day), next));
        };
        Some((self.at_time(day, time), self.after_range(end)))
    }

    /// Passes the second time of "from 9:00 to 14:00": the first one counts.
    fn after_range(&self, at: usize) -> usize {
        let text = self.hits.text;
        let is_range = text
            .word(at)
            .is_some_and(|word| matches!(word, "-" | "to") || self.words.at.has(word));
        let second = is_range.then(|| time::time_at(text, self.words, at + 1, true));
        second.flatten().map_or(at, |(_, end)| end)
    }
}
