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
    /// `de` in `20 de gener`, `d` in `gruodžio 20 d.`
    fillers: Vec<String>,
}

impl Names {
    pub fn of(dates: &Dates) -> Self {
        let forms = |day: NaiveDate, shapes: &[Shape]| {
            let at = day.and_time(NaiveTime::MIN);
            let forms = shapes.iter().map(|shape| dates.write(*shape, at));
            forms.flat_map(|form| words(&form.to_lowercase())).collect()
        };
        // A date may inflect the name.
        let month_shapes = [
            Shape::Month,
            Shape::ShortMonth,
            Shape::Day,
            Shape::ShortDay,
            Shape::Date,
            Shape::ShortDate,
        ];
        let months: Vec<_> = (1..=12)
            .filter_map(|month| NaiveDate::from_ymd_opt(2026, month, 20))
            .map(|day| forms(day, &month_shapes))
            .collect();
        let mut fillers: Vec<String> = months.concat();
        fillers.retain(|word| is_shared(&months, word));
        // A Monday.
        let monday = NaiveDate::from_ymd_opt(2026, 12, 28);
        let days = (0..7).filter_map(|day| monday?.checked_add_days(Days::new(day)));
        let day_shapes = [Shape::WholeWeekday, Shape::Weekday];
        Self {
            months: distinct(months),
            weekdays: distinct(days.map(|day| forms(day, &day_shapes)).collect()),
            fillers,
        }
    }
}

impl Rules {
    /// 1 for `january`, `Jan` or `января`. `None` when no month or more than
    /// one is meant.
    pub fn month_named(&self, word: &str) -> Option<u32> {
        let index = meant(&self.names.months, &self.names.weekdays, word)?;
        u32::try_from(index + 1).ok()
    }

    /// Words that stand in every date and mean nothing: `de`, `d.`, `ta’`.
    pub fn is_date_filler(&self, word: &str) -> bool {
        let known = &self.names.fillers;
        let typed = words(&fold(word));
        let is_known = |word: &String| known.iter().any(|filler| fold(filler) == *word);
        !typed.is_empty() && typed.iter().all(is_known)
    }

    pub fn weekday_named(&self, word: &str) -> Option<Weekday> {
        let index = meant(&self.names.weekdays, &self.names.months, word)?;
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
    let names = names.iter().map(|name| {
        let own = name.iter().filter(|word| !is_shared(&names, word));
        own.cloned().collect()
    });
    names.collect()
}

fn is_shared(names: &[Vec<String>], word: &String) -> bool {
    names.iter().filter(|name| name.contains(word)).count() > 1
}

fn meant(names: &[Vec<String>], others: &[Vec<String>], text: &str) -> Option<usize> {
    // With its accents first: in Slovak `st` is a Wednesday and `št` the day
    // after.
    if let Some(exact) = spelled(names, text) {
        return Some(exact);
    }
    // In Hungarian `szept` is a month and only looks like `szerda`, a day.
    if spelled(others, text).is_some() {
        return None;
    }
    words(&fold(text))
        .iter()
        .find_map(|word| closest(names, word))
}

fn spelled(names: &[Vec<String>], text: &str) -> Option<usize> {
    let position = |word: String| names.iter().position(|forms| forms.contains(&word));
    words(&text.to_lowercase()).into_iter().find_map(position)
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
