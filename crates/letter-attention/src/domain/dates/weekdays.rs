//! "Friday", "next Tuesday", "Freitag, den 8. Januar".

use chrono::Weekday;

use super::absolute::{Day, DayReader, Shape};
use crate::domain::demand::Topic;

impl DayReader<'_> {
    /// "Tuesday the 5th": the number says which Tuesday, the weekday says that
    /// it is a day.
    fn numbered(&self, at: usize) -> Option<(Day, usize)> {
        let (day, next) = self.day_of_month(at)?;
        let shape = Shape::Plain;
        Some((Day { shape, ..day }, next))
    }

    pub(super) fn weekday(&self, at: usize) -> Option<(Day, usize)> {
        const DAYS: [Weekday; 7] = [
            Weekday::Mon,
            Weekday::Tue,
            Weekday::Wed,
            Weekday::Thu,
            Weekday::Fri,
            Weekday::Sat,
            Weekday::Sun,
        ];
        let word = self.word(at)?;
        // Polish and Czech "do" is "by", and a German Thursday.
        if self.marks.ending(Topic::By, at).is_some() {
            return None;
        }
        let found = self.words.weekdays.iter().position(|day| day.has(word))?;
        // "Friday, 15 January", "Freitag, den 8. Januar": the date says more.
        let mut next = at + 1;
        while next < at + 4
            && self
                .word(next)
                .is_some_and(|word| matches!(word, "," | ".") || self.words.this.has(word))
        {
            next += 1;
        }
        let exact = self
            .in_figures(next)
            .or_else(|| self.day_then_month(next))
            .or_else(|| self.month_then_day(next))
            .or_else(|| self.numbered(next));
        if exact.is_some() {
            return exact;
        }
        // "Mi", "do" and "so" are words in half of the languages.
        let is_led = |at: usize| {
            self.marks.ending(Topic::By, at).is_some()
                || self.word(at).is_some_and(|word| self.words.this.has(word))
        };
        if word.is_ascii() && word.len() <= 2 && !at.checked_sub(1).is_some_and(is_led) {
            return None;
        }
        let before = at.checked_sub(1).and_then(|before| self.word(before));
        let is_next = before.is_some_and(|word| self.words.next.has(word));
        let (date, other) = match self.clock.weekday(DAYS[found], is_next) {
            Some((date, other)) => (Some(date), other),
            None => (None, None),
        };
        let shape = Shape::Spoken;
        Some((Day { date, other, shape }, at + 1))
    }
}
