//! The rules of a language, from the CLDR.

mod data;
mod dates;
mod names;
mod numbers;

use std::{cmp::Ordering, sync::OnceLock};

use chrono::Weekday;
use icu_calendar::week::WeekInformation;
use icu_collator::{Collator, CollatorBorrowed, options::CollatorOptions};
use icu_list::{ListFormatter, options::ListFormatterOptions};
use icu_locale_core::Locale;

use data::held;
pub use dates::Shape;

use crate::Language;

static KNOWN: [OnceLock<Rules>; Language::COUNT] = [const { OnceLock::new() }; Language::COUNT];

/// How a language writes numbers, dates and lists, and how it sorts.
pub struct Rules {
    numbers: numbers::Numbers,
    dates: dates::Dates,
    names: names::Names,
    lists: ListFormatter,
    order: Collator,
    week: WeekInformation,
}

impl Language {
    /// They are read when they are first needed and stay.
    pub fn rules(self) -> &'static Rules {
        KNOWN[self.index()].get_or_init(|| {
            let tag = match self.tag() {
                // Dates of an American would mislead most readers in Europe.
                "en" | "en-XA" => "en-GB",
                other => other,
            };
            let locale = Locale::try_from_str(tag).expect("the tags are constants that parse");
            Rules::read(&locale)
        })
    }
}

impl Rules {
    /// Those of the language that the interface speaks now.
    pub fn current() -> &'static Self {
        Language::current().rules()
    }

    fn read(locale: &Locale) -> Self {
        let provider = data::provider();
        let dates = dates::Dates::read(locale);
        Self {
            numbers: numbers::Numbers::read(locale),
            names: names::Names::of(&dates),
            dates,
            lists: held(ListFormatter::try_new_and_with_buffer_provider(
                provider,
                locale.into(),
                ListFormatterOptions::default(),
            )),
            order: held(Collator::try_new_with_buffer_provider(
                provider,
                locale.into(),
                CollatorOptions::default(),
            )),
            week: held(WeekInformation::try_new_with_buffer_provider(
                provider,
                locale.into(),
            )),
        }
    }

    /// `Anna, Björn and Zoë`.
    pub fn list<T: AsRef<str>>(&self, items: impl IntoIterator<Item = T>) -> String {
        let items: Vec<T> = items.into_iter().collect();
        let items = items.iter().map(AsRef::as_ref);
        self.lists.format_to_string(items)
    }

    /// The order of names in a list that people look through.
    pub fn compare(&self, one: &str, other: &str) -> Ordering {
        let order: CollatorBorrowed<'_> = self.order.as_borrowed();
        order.compare(one, other)
    }

    pub fn first_weekday(&self) -> Weekday {
        dates::weekday(self.week.first_weekday)
    }
}

/// A sentence that ends in a date must not end in two full stops: many
/// languages write `28. Dez.` or `2026 г.` with one of its own.
pub fn sentence(text: &str) -> String {
    match text.strip_suffix("..") {
        Some(rest) => format!("{rest}."),
        None => text.to_owned(),
    }
}
