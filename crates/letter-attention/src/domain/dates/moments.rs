//! A day and the time that stands before or behind it.

use super::{
    Lead, Meaning, Reader,
    absolute::{Day, Shape},
    clock::Time,
    time,
};

impl Reader<'_> {
    /// "by 17:00", "до 12:00 5 января"
    pub(super) fn moment(&self, at: usize, by: Option<usize>) -> Option<(Meaning, usize)> {
        let text = self.hits.text;
        let is_expected = by.is_some();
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
    pub(super) fn day(&self, at: usize, lead: Lead) -> Option<(Meaning, usize)> {
        let text = self.hits.text;
        let (day, next) = self.days.read(at)?;
        // "15.01'e kadar", "01.15-ig": the word for "by" may stand behind.
        let has_lead = lead != Lead::None || self.by_behind(at, next).is_some();
        if day.shape == Shape::Weak && !has_lead {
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
        let is_range = text.word(at).is_some_and(|word| {
            word == "-" || self.words.through.has(word) || self.words.at.has(word)
        });
        let second = is_range.then(|| time::time_at(text, self.words, at + 1, true));
        second.flatten().map_or(at, |(_, end)| end)
    }
}
