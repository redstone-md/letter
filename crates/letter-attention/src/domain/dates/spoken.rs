//! "Tomorrow", "end of the week", "end of January".

use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::absolute::{Day, DayReader, Shape, date, small, year};
use crate::domain::demand::Topic;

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
            // For some the week ends on Friday, for others on Sunday.
            let friday = self.clock.weekday(Weekday::Fri, false).map(|found| found.0);
            let sunday = self.clock.weekday(Weekday::Sun, false).map(|found| found.0);
            let date = friday.min(sunday);
            let other = sunday.filter(|_| date != sunday);
            let shape = Shape::Spoken;
            return Some((Day { date, other, shape }, last + 1));
        }
        if let Some(last) = self.marks.starting(Topic::MonthEnd, at) {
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

    /// "By the 5th", "до 5-го числа": the next day of that number.
    pub(super) fn day_of_month(&self, at: usize) -> Option<(Day, usize)> {
        const MARKS: [&str; 6] = ["st", "nd", "rd", "th", "го", "числа"];
        let day = small(self.word(at)?, 31)?;
        let is_mark = |index| self.word(index).is_some_and(|word| MARKS.contains(&word));
        if !is_mark(at + 1) {
            return None;
        }
        let next = if is_mark(at + 2) { at + 3 } else { at + 2 };
        Some((Day::new(self.clock.next_day(day), Shape::Weak), next))
    }
}
