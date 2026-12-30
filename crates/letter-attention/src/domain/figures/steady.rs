//! Whether each number of a mail is one that its place had before.
//!
//! `odd_one` finds what is far from everything usual, and a blood sugar of 2.7
//! after 5.1 to 7.4 is not far. Where nobody can read the words beside it, a
//! number counts as usual only inside what was seen.

use chrono::{DateTime, Datelike, Utc};

use super::{ENOUGH, ONE, known, reading::is_amount};
use crate::model::figure::{Figure, FoundFigure};

/// A counter that began anew has come this far at most, in thousandths.
const BEGUN: i64 = 7 * ONE;
/// Days of January in which a counter of the year begins anew.
const FIRST_DAYS: u32 = 7;

/// `earlier` holds the newest mail first; `text` is what the figures were read
/// from. What a payment amounts to is another number each time, and `odd_one`
/// has judged it.
pub(crate) fn are_usual(found: &[FoundFigure], earlier: &[Vec<Figure>], text: &str) -> bool {
    let mut accounts = found.iter().map(|found| found.figure);
    accounts.all(|it| !known::is_account(it.value) || known::is_usual(it, earlier))
        && first_unlike(found, earlier, text, |value, values| {
            !is_usual(value, values)
        })
        .is_none()
}

/// The first number that is further from the earlier ones of its place than
/// those are from each other. Where a place has few, nothing can be said.
pub(crate) fn first_beyond<'f>(
    found: &'f [FoundFigure],
    earlier: &[Vec<Figure>],
    text: &str,
) -> Option<&'f FoundFigure> {
    first_unlike(found, earlier, text, |value, values| {
        values.len() >= ENOUGH && !counts_on(value, values) && is_beyond(value, values)
    })
}

fn first_unlike<'f>(
    found: &'f [FoundFigure],
    earlier: &[Vec<Figure>],
    text: &str,
    is_unlike: impl Fn(i64, &[i64]) -> bool,
) -> Option<&'f FoundFigure> {
    let values = found
        .iter()
        .filter(|found| !known::is_account(found.figure.value));
    values.into_iter().find(|found| {
        let place = found.figure.place;
        let values: Vec<i64> = earlier
            .iter()
            .filter_map(|mail| mail.iter().find(|figure| figure.place == place))
            .map(|figure| figure.value)
            .collect();
        let quote = text.get(found.source.start..found.source.end);
        is_unlike(found.figure.value, &values) && !quote.is_some_and(is_amount)
    })
}

/// 150 beats after 70 to 74, but not 76.
fn is_beyond(value: i64, values: &[i64]) -> bool {
    let (Some(least), Some(most)) = (values.iter().min(), values.iter().max()) else {
        return false;
    };
    let changes = most - least;
    value > most + changes || value < least - changes
}

fn is_usual(value: i64, newest_first: &[i64]) -> bool {
    let (Some(least), Some(most)) = (newest_first.iter().min(), newest_first.iter().max()) else {
        return false;
    };
    if newest_first.len() < ENOUGH {
        return *least == value && *most == value;
    }
    (*least..=*most).contains(&value) || counts_on(value, newest_first)
}

/// The number of an order or of a day: it has grown with every mail.
fn counts_on(value: i64, newest_first: &[i64]) -> bool {
    let mut steps = newest_first.windows(2);
    newest_first.first().is_some_and(|last| value > *last) && steps.all(|two| two[0] > two[1])
}

/// The day of the year, the week and the number of a report begin at one in
/// January. What counted one by one until then has not fallen.
pub(super) fn begins_anew(value: i64, newest_first: &[i64], at: DateTime<Utc>) -> bool {
    let is_new_year = at.month() == 1 && at.day() <= FIRST_DAYS;
    if !is_new_year || !(ONE..=BEGUN).contains(&value) {
        return false;
    }
    let last_year = newest_first.iter().skip_while(|value| **value <= BEGUN);
    let last_year: Vec<i64> = last_year.copied().collect();
    let mut steps = last_year.windows(2).map(|two| two[0] - two[1]);
    let has_counted = match (last_year.first(), last_year.last()) {
        (Some(last), Some(first)) => last - first >= 2 * ONE,
        _ => false,
    };
    has_counted && steps.all(|step| step == 0 || step == ONE)
}
