//! Names of days and months as people type them: whole, cut short, inflected
//! and without accents.

use chrono::{Days, NaiveDate, NaiveTime, Weekday};
use letter_core::fold;

use super::{Rules, Shape, dates::Dates};

/// Fewer letters are shared by too many names, and two make a small word of
/// their own: `20 de gener` is not in December.
const STEM: usize = 3;
/// How many letters an ending may have that the known forms lack.
const ENDING: usize = 3;

pub struct Names {
    /// Known forms, January first.
    months: Vec<Vec<String>>,
    /// Known forms, Monday first.
    weekdays: Vec<Vec<String>>,
}

impl Names {
    pub fn of(dates: &Dates) -> Self {
        let forms = |day: NaiveDate, shapes: &[Shape]| {
            let at = day.and_time(NaiveTime::MIN);
            let forms = shapes.iter().map(|shape| dates.write(*shape, at));
            forms.flat_map(|form| words(&form.to_lowercase())).collect()
        };
        let months = (1..=12).filter_map(|month| NaiveDate::from_ymd_opt(2026, month, 20));
        // A Monday.
        let monday = NaiveDate::from_ymd_opt(2026, 12, 28);
        let days = (0..7).filter_map(|day| monday?.checked_add_days(Days::new(day)));
        // A date may inflect the name.
        let month_shapes = [Shape::Month, Shape::ShortMonth, Shape::Day, Shape::ShortDay];
        let day_shapes = [Shape::WholeWeekday, Shape::Weekday];
        Self {
            months: distinct(months.map(|day| forms(day, &month_shapes)).collect()),
            weekdays: distinct(days.map(|day| forms(day, &day_shapes)).collect()),
        }
    }
}

impl Rules {
    /// 1 for `january`, `Jan` or `января`. `None` when no month or more than
    /// one is meant.
    pub fn month_named(&self, word: &str) -> Option<u32> {
        let index = meant(&self.names.months, word)?;
        u32::try_from(index + 1).ok()
    }

    pub fn weekday_named(&self, word: &str) -> Option<Weekday> {
        let index = meant(&self.names.weekdays, word)?;
        Weekday::try_from(u8::try_from(index).ok()?).ok()
    }
}

fn words(text: &str) -> Vec<String> {
    let words = text.split(|sign: char| !sign.is_alphabetic());
    words
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Without the words that several names share, such as `Dydd` in `Dydd Llun`
/// or `de` in `20 de gener`.
fn distinct(names: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let is_shared = |word: &String| names.iter().filter(|name| name.contains(word)).count() > 1;
    let names = names.iter().map(|name| {
        let own = name.iter().filter(|word| !is_shared(word));
        own.cloned().collect()
    });
    names.collect()
}

fn meant(names: &[Vec<String>], text: &str) -> Option<usize> {
    // With its accents first: in Slovak `st` is a Wednesday and `št` the day
    // after.
    let exact = |word: String| names.iter().position(|forms| forms.contains(&word));
    let exact = words(&text.to_lowercase()).into_iter().find_map(exact);
    exact.or_else(|| {
        words(&fold(text))
            .iter()
            .find_map(|word| closest(names, word))
    })
}

fn closest(names: &[Vec<String>], word: &str) -> Option<usize> {
    let closeness = |forms: &Vec<String>| {
        let shared = forms.iter().map(|form| shared(&fold(form), word));
        shared.max().unwrap_or_default()
    };
    let best = names.iter().map(closeness).max().filter(|best| *best > 0)?;
    let mut found = (0..names.len()).filter(|index| closeness(&names[*index]) == best);
    found.next().filter(|_| found.next().is_none())
}

/// How many letters a word shares with a name that it may stand for.
fn shared(name: &str, word: &str) -> usize {
    let same = name.chars().zip(word.chars()).take_while(|(a, b)| a == b);
    let same = same.count();
    let length = word.chars().count();
    if name == word {
        return usize::MAX;
    }
    if same >= STEM && length - same <= ENDING {
        same
    } else {
        0
    }
}
