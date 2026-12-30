//! "Tomorrow", "end of the week", "end of January".

use chrono::{Datelike, Days, Months, NaiveDate, Weekday};

use super::absolute::{Day, DayReader, Shape, date, small, year};
use crate::domain::demand::{Token, Topic, WordSet};

impl DayReader<'_> {
    pub(super) fn spoken(&self, at: usize) -> Option<(Day, usize)> {
        let today = self.clock.today();
        let ahead = |days| today?.checked_add_days(Days::new(days));
        let month_end = |month: u32, year: i32| {
            let (year, month) = if month == 12 {
                (year + 1, 1)
            } else {
                (year, month + 1)
            };
            NaiveDate::from_ymd_opt(year, month, 1)?.pred_opt()
        };
        for (topic, days) in [
            (Topic::AfterTomorrow, 2),
            (Topic::Tomorrow, 1),
            (Topic::Today, 0),
        ] {
            if let Some(last) = self.marks.starting(topic, at) {
                // "до вечора п'ятниці", "до вечера 5 января"
                let named = self
                    .weekday(last + 1)
                    .or_else(|| self.day_then_month(last + 1));
                if topic == Topic::Today && named.is_some() {
                    return named;
                }
                return Some((Day::new(ahead(days), Shape::Spoken), last + 1));
            }
        }
        if let Some(last) = self.marks.starting(Topic::DayEnd, at) {
            // "the end of the day tomorrow"
            let named =
                (last + 1..last + 4).find_map(|next| self.marks.starting(Topic::Tomorrow, next));
            let day = Day::new(ahead(u64::from(named.is_some())), Shape::Spoken);
            return Some((day, named.unwrap_or(last) + 1));
        }
        if let Some(last) = self.marks.starting(Topic::WeekEnd, at) {
            return Some((self.week_end(0), last + 1));
        }
        if let Some(last) = self.marks.starting(Topic::MonthEnd, at) {
            // "The end of the month of January"
            if let Some(month) = self.month(last + 1) {
                let first = self.clock.with_year(month, 1);
                let date = first.and_then(|first| month_end(month, first.year()));
                return Some((Day::new(date, Shape::Plain), last + 2));
            }
            let date = today.and_then(|today| month_end(today.month(), today.year()));
            return Some((Day::new(date, Shape::Spoken), last + 1));
        }
        // Before "end of January": both begin with the same word.
        if let Some(last) = self.marks.starting(Topic::YearEnd, at) {
            let date = today.and_then(|today| month_end(12, today.year()));
            return Some((Day::new(date, Shape::Spoken), last + 1));
        }
        if self.word(at).is_some_and(|word| self.words.end.has(word)) {
            let named = self.skip(at + 1);
            if self
                .word(named)
                .is_some_and(|word| self.words.next.has(word))
            {
                let is = |set: &WordSet| self.word(named + 1).is_some_and(|word| set.has(word));
                if is(&self.words.week) {
                    return Some((self.week_end(7), named + 2));
                }
                if is(&self.words.month) {
                    let next = today?.checked_add_months(Months::new(1))?;
                    let date = month_end(next.month(), next.year());
                    return Some((Day::new(date, Shape::Spoken), named + 2));
                }
            }
            let Some(month) = self.month(named) else {
                return self.weekday(named);
            };
            let year = self.word(named + 1).and_then(year);
            let first = match year {
                Some(year) => date(year, month, 1),
                None => self.clock.with_year(month, 1),
            };
            let date = first.and_then(|first| month_end(month, first.year()));
            let end = if year.is_some() { named + 2 } else { named + 1 };
            return Some((Day::new(date, Shape::Plain), end));
        }
        None
    }

    /// The end of the week that comes `later` days after this one. For some it
    /// ends on Friday, for others on Sunday.
    fn week_end(&self, later: u64) -> Day {
        let end = |weekday| {
            let (day, _) = self.clock.weekday(weekday, false)?;
            day.checked_add_days(Days::new(later))
        };
        let (friday, sunday) = (end(Weekday::Fri), end(Weekday::Sun));
        let date = friday.min(sunday);
        Day {
            date,
            other: sunday.filter(|_| date != sunday),
            shape: Shape::Spoken,
        }
    }

    /// "By the 5th", "до 5-го числа", "bis zum 5.": the next day of that number.
    pub(super) fn day_of_month(&self, at: usize) -> Option<(Day, usize)> {
        let day = small(self.word(at)?, 31)?;
        let is_mark = |index| {
            let word = self.word(index);
            word.is_some_and(|word| self.words.day_mark.has(word))
        };
        if !is_mark(at + 1) {
            return self
                .is_bare_day(at)
                .then(|| (Day::new(self.clock.next_day(day), Shape::Weak), at + 1));
        }
        let next = if is_mark(at + 2) { at + 3 } else { at + 2 };
        Some((Day::new(self.clock.next_day(day), Shape::Weak), next))
    }
    /// "Le 5", "zum 5.": the word before says that the number is a day, unless
    /// something is counted: "zum 5. Mal".
    fn is_bare_day(&self, at: usize) -> bool {
        let is_led = at
            .checked_sub(1)
            .and_then(|before| self.word(before))
            .is_some_and(|word| self.words.bare_day.has(word));
        let behind = if self.word(at + 1) == Some(".") {
            at + 2
        } else {
            at + 1
        };
        let counts = |token: &Token| {
            let word = self.word(behind).unwrap_or_default();
            token.sentence == self.text.tokens()[at].sentence
                && (word == "%" || word.contains(char::is_alphanumeric))
                && !self.words.at.has(word)
        };
        is_led && !self.text.tokens().get(behind).is_some_and(counts)
    }
}
