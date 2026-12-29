//! Months and years beside a long list.

use chrono::NaiveDate;

/// A place on the scale beside a list, as a share of its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub day: NaiveDate,
    /// The first month of a year from above, which is named by the year.
    pub is_year: bool,
    pub share: f32,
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

    use chrono::{Datelike, Days};

    use super::{super::lines::Lines, *};
    use crate::{session::Order, shared::dates::first_id_of};

    #[test]
    fn years_keep_their_place_on_a_crowded_scale() {
        let newest = NaiveDate::from_ymd_opt(2026, 12, 28).expect("a date");
        let ids = (0..900)
            .step_by(10)
            .map(|back| first_id_of(newest - Days::new(back)))
            .collect();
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
