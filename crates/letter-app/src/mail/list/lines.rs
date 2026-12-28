//! The lines of a list: headings of days, messages, and what stands at the end.
//! Half a million messages are a few thousand days, so only these are kept.

use chrono::{Datelike, NaiveDate};
use letter_mail::MessageId;

use crate::{session::Order, shared::dates::day_of};

/// All lines are equally high, which keeps the list virtual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The day of the messages below.
    Day(NaiveDate),
    /// The position of a message or of a chat.
    Row(usize),
    /// So much quiet mail of a day, folded or not.
    Quiet(NaiveDate, usize),
    Note(Note),
}

/// What the end of a list says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// A search shows so many of its results.
    Cut(usize),
    /// Unread mail from before the start date, which has a list of its own.
    Older(u64),
    /// Older mail is still being read: so much of so much is here.
    Reading { here: u64, all: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Section {
    /// `None` in a list without headings.
    day: Option<NaiveDate>,
    first_line: usize,
    first_row: usize,
    rows: usize,
    quiet: usize,
}

impl Section {
    fn heading(self) -> usize {
        usize::from(self.day.is_some())
    }

    fn lines(self) -> usize {
        self.heading() + self.rows + usize::from(self.quiet > 0)
    }
}

/// A place on the scale beside a list, as a share of its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub day: NaiveDate,
    /// The first month of a year from above, which is named by the year.
    pub is_year: bool,
    pub share: f32,
}

#[derive(Debug, Default, PartialEq)]
pub struct Lines {
    sections: Vec<Section>,
    notes: Vec<Note>,
}

impl Lines {
    /// One line for each of `count` rows.
    pub fn plain(count: usize, notes: Vec<Note>) -> Self {
        let section = Section {
            day: None,
            first_line: 0,
            first_row: 0,
            rows: count,
            quiet: 0,
        };
        Self {
            sections: Vec::from_iter((count > 0).then_some(section)),
            notes,
        }
    }

    /// Puts a heading above each day, and a line for its quiet mail below it.
    pub fn by_day(order: &Order, notes: Vec<Note>) -> Self {
        let mut sections: Vec<Section> = Vec::new();
        let (mut line, mut row, mut last) = (0, 0, None);
        loop {
            let shown = order.shown().get(row).copied();
            let Some(newest) = shown.max(order.quiet_below(last)) else {
                break;
            };
            let day = day_of(newest);
            let section = Section {
                day: Some(day),
                first_line: line,
                first_row: row,
                rows: order.rows_of(day).len(),
                quiet: order.quiet_of(day),
            };
            line += section.lines();
            row += section.rows;
            last = Some(day);
            sections.push(section);
        }
        Self { sections, notes }
    }

    pub fn len(&self) -> usize {
        let last = self.sections.last();
        last.map_or(0, |last| last.first_line + last.lines()) + self.notes.len()
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn at(&self, line: usize) -> Option<Line> {
        let after = self.sections.partition_point(|it| it.first_line <= line);
        let section = self.sections.get(after.checked_sub(1)?)?;
        let mut rest = line - section.first_line;
        if let Some(day) = section.day {
            if rest == 0 {
                return Some(Line::Day(day));
            }
            rest -= 1;
        }
        if rest < section.rows {
            return Some(Line::Row(section.first_row + rest));
        }
        rest -= section.rows;
        if let Some(day) = section.day.filter(|_| section.quiet > 0) {
            if rest == 0 {
                return Some(Line::Quiet(day, section.quiet));
            }
            rest -= 1;
        }
        self.notes.get(rest).copied().map(Line::Note)
    }

    /// The line on which a message stands.
    pub fn line_of(&self, row: usize) -> Option<usize> {
        let after = self.sections.partition_point(|it| it.first_row <= row);
        // Days without a row of their own begin at the row of the next one.
        let mut sections = self.sections[..after].iter().rev();
        let section = sections.find(|it| (it.first_row..it.first_row + it.rows).contains(&row))?;
        Some(section.first_line + section.heading() + row - section.first_row)
    }

    fn line_of_day(&self, day: NaiveDate) -> Option<usize> {
        // Newer days stand above.
        let index = self
            .sections
            .partition_point(|it| it.day.is_some_and(|other| other > day));
        self.sections.get(index).map(|it| it.first_line)
    }

    /// What holds its place on the screen when the list changes.
    pub fn anchor(&self, line: usize, order: &Order) -> Option<Anchor> {
        match self.at(line)? {
            Line::Day(day) | Line::Quiet(day, _) => Some(Anchor::Day(day)),
            Line::Row(row) => Some(Anchor::Message(*order.shown().get(row)?)),
            Line::Note(_) => None,
        }
    }

    pub fn line_of_anchor(&self, anchor: Anchor, order: &Order) -> Option<usize> {
        match anchor {
            Anchor::Day(day) => self.line_of_day(day),
            Anchor::Message(id) => {
                let below = order.shown().partition_point(|other| *other > id);
                self.line_of(below).or_else(|| self.line_of_day(day_of(id)))
            }
        }
    }

    /// Where each month begins, from the newest on.
    pub fn marks(&self) -> Vec<Mark> {
        let height = self.len().max(1) as f32;
        let mut marks: Vec<Mark> = Vec::new();
        for section in &self.sections {
            let Some(day) = section.day else { continue };
            let last = marks.last().map(|mark| mark.day);
            let is_year = last.is_some_and(|last| last.year() != day.year());
            if is_year || last.is_none_or(|last| last.month() != day.month()) {
                marks.push(Mark {
                    day,
                    is_year,
                    share: section.first_line as f32 / height,
                });
            }
        }
        marks
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Day(NaiveDate),
    Message(MessageId),
}

/// The marks that have room, `gap` apart as a share of the height. Years come
/// first, then the months before the first of them: a month further down could
/// be of any year.
pub fn with_room(marks: &[Mark], gap: f32) -> Vec<Mark> {
    let mut placed: Vec<Mark> = Vec::new();
    let (years, months): (Vec<_>, Vec<_>) = marks.iter().copied().partition(|mark| mark.is_year);
    let newest = years.first().map_or(1., |year| year.share);
    let months = months.into_iter().filter(|month| month.share < newest);
    for mark in years.into_iter().chain(months) {
        let has_room = placed
            .iter()
            .all(|other: &Mark| (other.share - mark.share).abs() >= gap);
        if has_room && mark.share + gap <= 1. {
            placed.push(mark);
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use chrono::Days;

    use super::*;
    use crate::shared::dates::first_id_of;

    fn day(back: u64) -> NaiveDate {
        let today = NaiveDate::from_ymd_opt(2026, 12, 28).expect("a date");
        today - Days::new(back)
    }

    fn at(back: u64, number: i64) -> MessageId {
        MessageId(first_id_of(day(back)).0 + number)
    }

    #[test]
    fn a_day_has_a_heading_its_mail_and_a_line_for_quiet_mail() {
        let ids = vec![at(0, 9), at(0, 5), at(0, 3), at(1, 4), at(3, 1)];
        // All mail of yesterday is quiet.
        let quiet = vec![at(0, 5), at(1, 4)];
        let order = Order::new(ids, quiet, HashSet::new(), true);
        let lines = Lines::by_day(&order, vec![Note::Older(7)]);
        let all: Vec<_> = (0..lines.len()).filter_map(|line| lines.at(line)).collect();
        let expected = [
            Line::Day(day(0)),
            Line::Row(0),
            Line::Row(1),
            Line::Quiet(day(0), 1),
            Line::Day(day(1)),
            Line::Quiet(day(1), 1),
            Line::Day(day(3)),
            Line::Row(2),
            Line::Note(Note::Older(7)),
        ];
        assert_eq!(all, expected);
        assert_eq!(lines.at(9), None);
        assert_eq!(
            [0, 1, 2, 3].map(|row| lines.line_of(row)),
            [Some(1), Some(2), Some(7), None]
        );
    }

    #[test]
    fn a_line_is_found_again_after_its_message_left() {
        let order = |ids| Order::new(ids, Vec::new(), HashSet::new(), true);
        let before = order(vec![at(0, 5), at(1, 4), at(2, 3)]);
        let lines = Lines::by_day(&before, Vec::new());
        let anchor = lines.anchor(3, &before).expect("a message");
        assert_eq!(anchor, Anchor::Message(at(1, 4)));

        let more = order(vec![at(0, 6), at(0, 5), at(1, 4), at(2, 3)]);
        let lines = Lines::by_day(&more, Vec::new());
        assert_eq!(lines.line_of_anchor(anchor, &more), Some(4));
        let gone = order(vec![at(0, 5), at(2, 3)]);
        let lines = Lines::by_day(&gone, Vec::new());
        assert_eq!(lines.line_of_anchor(anchor, &gone), Some(3));
    }

    #[test]
    fn years_keep_their_place_on_a_crowded_scale() {
        let ids = (0..900).step_by(10).map(|back| at(back, 1)).collect();
        let order = Order::new(ids, Vec::new(), HashSet::new(), true);
        let marks = Lines::by_day(&order, Vec::new()).marks();
        let years: Vec<_> = marks.iter().filter(|mark| mark.is_year).collect();
        assert_eq!(
            years.iter().map(|it| it.day.year()).collect::<Vec<_>>(),
            [2025, 2024]
        );
        let shown = with_room(&marks, 0.05);
        assert!(years.iter().all(|year| shown.contains(year)));
        let months = shown.iter().filter(|mark| !mark.is_year);
        assert!(shown.len() > years.len());
        assert!(months.into_iter().all(|month| month.day.year() == 2026));
    }
}
