//! "15 January 2027", "15.1.", "Friday", "end of the month".

use chrono::{NaiveDate, Weekday};

use super::{clock::Clock, marks::Marks};
use crate::domain::demand::{DateOrder, Text, Vocabulary};

/// A day as the words give it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    /// The earliest reading; `None` when there is no such day.
    pub date: Option<NaiveDate>,
    pub other: Option<NaiveDate>,
    pub shape: Shape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// With a month name or a year.
    Plain,
    /// "15.1.", which could also be an amount or a version.
    Weak,
    /// "Friday", "tomorrow".
    Spoken,
}

pub struct DayReader<'a> {
    pub text: &'a Text,
    pub words: &'a Vocabulary,
    pub marks: &'a Marks,
    pub clock: &'a Clock,
    /// "03/04" may be the fourth of March.
    pub order: DateOrder,
}

impl DayReader<'_> {
    /// Reads a day at word `at`; also returns the word after it.
    pub fn read(&self, at: usize) -> Option<(Day, usize)> {
        self.in_figures(at)
            .or_else(|| self.day_then_month(at))
            .or_else(|| self.month_then_day(at))
            .or_else(|| self.year_first(at))
            .or_else(|| self.weekday(at))
            .or_else(|| self.spoken(at))
            .or_else(|| self.day_of_month(at))
    }

    pub(super) fn word(&self, at: usize) -> Option<&str> {
        self.text.word(at)
    }

    /// 2027-01-15, 15.1.2027, 15/01/27, 15.1., 15. 1. 2027
    fn in_figures(&self, at: usize) -> Option<(Day, usize)> {
        let word = self.word(at)?;
        let sign = word.chars().find(|sign| !sign.is_ascii_digit());
        let Some(sign) = sign else {
            return self.in_spaced_figures(at);
        };
        // "03:04:40" in a log is a time.
        if !".-/".contains(sign) {
            return None;
        }
        let parts: Vec<u32> = word
            .split(sign)
            .map(|part| part.parse().ok().filter(|_| part.len() <= 4))
            .collect::<Option<_>>()?;
        match parts[..] {
            // "000/1204/26" is the number of a case.
            [first, second, _] if first <= 31 && second > 99 => None,
            [year, month, day] if year > 31 => {
                let date = date(year, month, day);
                (!self.is_time_stamp(at, date)).then_some((Day::exact(date), at + 1))
            }
            [first, second, year] => {
                let year = if year < 100 { year + 2000 } else { year };
                let by_day = date(year, second, first);
                let by_month = date(year, first, second);
                Some((self.either(sign, by_day, by_month, Shape::Plain), at + 1))
            }
            [first, second] if sign != '-' || self.leads_with_month(word) => {
                let by_day = self.clock.with_year(second, first);
                let by_month = self.clock.with_year(first, second);
                let is_day = (1..=12).contains(&second) && (1..=31).contains(&first)
                    || (sign == '/' || self.month_may_lead(sign, Shape::Weak))
                        && (1..=12).contains(&first)
                        && (1..=31).contains(&second);
                let next = at + 1;
                let next = if self.word(next) == Some(".") {
                    next + 1
                } else {
                    next
                };
                // "15.1. 2027"
                let year = self.word(next).and_then(year);
                if let Some(year) = year.filter(|_| is_day) {
                    let by_day = date(year, second, first);
                    let by_month = date(year, first, second);
                    return Some((self.either(sign, by_day, by_month, Shape::Plain), next + 1));
                }
                is_day.then(|| (self.either(sign, by_day, by_month, Shape::Weak), at + 1))
            }
            _ => None,
        }
    }

    /// "2026-12-28T02:00:01" of today or earlier: a log says when something
    /// happened.
    fn is_time_stamp(&self, at: usize, date: Option<NaiveDate>) -> bool {
        let is_glued = matches!(self.text.tokens().get(at..at + 2),
            Some([day, time]) if day.end == time.start);
        let mut time = self.word(at + 1).unwrap_or_default().chars();
        let is_time = time.next() == Some('t') && time.next().is_some_and(|it| it.is_ascii_digit());
        let is_past = date
            .zip(self.clock.today())
            .is_some_and(|(date, today)| date <= today);
        is_glued && is_time && is_past
    }

    fn in_spaced_figures(&self, at: usize) -> Option<(Day, usize)> {
        if let Some(year) = year(self.word(at)?).filter(|_| self.word(at + 1) == Some(".")) {
            // "2027. 01. 15."
            let (month, day) = (
                small(self.word(at + 2)?, 12)?,
                small(self.word(at + 4)?, 31)?,
            );
            return Some((Day::exact(date(year, month, day)), at + 5));
        }
        let day = small(self.word(at)?, 31)?;
        let month = small(self.word(at + 2)?, 12)?;
        if self.word(at + 1) != Some(".") || self.word(at + 3) != Some(".") {
            return None;
        }
        let found = match self.word(at + 4).and_then(year) {
            Some(year) => (Day::exact(date(year, month, day)), at + 5),
            None => (
                Day::new(self.clock.with_year(month, day), Shape::Weak),
                at + 4,
            ),
        };
        Some(found)
    }

    /// With two orders the earlier day counts and the later one is shown.
    fn either(
        &self,
        sign: char,
        by_day: Option<NaiveDate>,
        by_month: Option<NaiveDate>,
        shape: Shape,
    ) -> Day {
        let by_month = by_month.filter(|_| self.month_may_lead(sign, shape));
        let (date, other) = match (by_day, by_month) {
            (Some(one), Some(two)) if one != two => (Some(one.min(two)), Some(one.max(two))),
            (one, two) => (one.or(two), None),
        };
        Day { date, other, shape }
    }

    /// Where the year stands first, so does the month in a date without it.
    fn month_may_lead(&self, sign: char, shape: Shape) -> bool {
        match self.order {
            DateOrder::DayFirst => false,
            DateOrder::MonthOrDay => sign != '.',
            DateOrder::YearFirst => shape == Shape::Weak,
        }
    }

    /// "01-15", which is no span such as "3-5".
    fn leads_with_month(&self, word: &str) -> bool {
        self.order == DateOrder::YearFirst && word.len() == 5 && word.starts_with('0')
    }

    pub(super) fn month(&self, at: usize) -> Option<u32> {
        let word = self.word(at)?;
        let found = self.words.months.iter().position(|month| month.has(word))?;
        u32::try_from(found + 1).ok()
    }

    /// Passes "th", "го", "of", full stops and commas.
    pub(super) fn skip(&self, mut at: usize) -> usize {
        let most = at + 3;
        while at < most
            && self
                .word(at)
                .is_some_and(|word| word == "." || word == "," || self.words.ordinal.has(word))
        {
            at += 1;
        }
        at
    }

    /// 15 January 2027, 15-го января, 5. ledna
    pub(super) fn day_then_month(&self, at: usize) -> Option<(Day, usize)> {
        let day = small(self.word(at)?, 99)?;
        let month_at = self.skip(at + 1);
        let month = self.month(month_at)?;
        // "The act of 29 August 1997" is no day of this year.
        let is_long_ago = |word: &str| word.len() == 4 && word.starts_with("19");
        if self.word(self.skip(month_at + 1)).is_some_and(is_long_ago) {
            return None;
        }
        Some(self.with_year(month, day, month_at + 1))
    }

    /// January 15th, 2027
    fn month_then_day(&self, at: usize) -> Option<(Day, usize)> {
        let month = self.month(at)?;
        let day_at = if self.word(at + 1) == Some(".") {
            at + 2
        } else {
            at + 1
        };
        let day = small(self.word(day_at)?, 31)?;
        Some(self.with_year(month, day, day_at + 1))
    }

    /// 2027. január 10.
    fn year_first(&self, at: usize) -> Option<(Day, usize)> {
        let year = year(self.word(at)?)?;
        let month_at = self.skip(at + 1);
        let month = self.month(month_at)?;
        let day = small(self.word(month_at + 1)?, 31)?;
        Some((Day::exact(date(year, month, day)), month_at + 2))
    }

    fn with_year(&self, month: u32, day: u32, after: usize) -> (Day, usize) {
        let year_at = self.skip(after);
        match self.word(year_at).and_then(year) {
            Some(year) => {
                let end = year_at + 1;
                let has_word = self.word(end).is_some_and(|word| self.words.year.has(word));
                let end = if has_word { end + 1 } else { end };
                (Day::exact(date(year, month, day)), end)
            }
            None => (
                Day::new(self.clock.with_year(month, day), Shape::Plain),
                after,
            ),
        }
    }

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

impl Day {
    pub(super) fn new(date: Option<NaiveDate>, shape: Shape) -> Self {
        Self {
            date,
            other: None,
            shape,
        }
    }

    fn exact(date: Option<NaiveDate>) -> Self {
        Self::new(date, Shape::Plain)
    }
}

pub(super) fn date(year: u32, month: u32, day: u32) -> Option<NaiveDate> {
    let year = i32::try_from(year).ok()?;
    let is_near = (2000..2100).contains(&year);
    is_near
        .then(|| NaiveDate::from_ymd_opt(year, month, day))
        .flatten()
}

pub(super) fn small(word: &str, most: u32) -> Option<u32> {
    let is_short = word.len() <= 2;
    let number = word.parse().ok().filter(|_| is_short)?;
    (1..=most).contains(&number).then_some(number)
}

pub(super) fn year(word: &str) -> Option<u32> {
    let number = word.parse().ok().filter(|_| word.len() == 4)?;
    (2000..2100).contains(&number).then_some(number)
}
