//! Single words that are asked one at a time: numbers, months, "not".

use serde::Deserialize;

use super::fold::fold;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenList {
    no: Vec<String>,
    helper: Vec<String>,
    small: Vec<String>,
    purpose: Vec<String>,
    next: Vec<String>,
    this: Vec<String>,
    into: Vec<String>,
    cause: Vec<String>,
    ago: Vec<String>,
    end: Vec<String>,
    at: Vec<String>,
    minute: Vec<String>,
    hour: Vec<String>,
    day: Vec<String>,
    week: Vec<String>,
    month: Vec<String>,
    working: Vec<String>,
    filler: Vec<String>,
    ordinal: Vec<String>,
    year: Vec<String>,
    /// Only for languages whose word for "within" also says how long
    /// something takes.
    #[serde(default)]
    loose: Vec<String>,
    weekdays: [String; 7],
    months: [String; 12],
    numbers: [String; 10],
}

/// Single words, asked one at a time.
#[derive(Debug, Default, Clone)]
pub struct Vocabulary {
    pub no: WordSet,
    pub helper: WordSet,
    pub small: WordSet,
    pub purpose: WordSet,
    pub next: WordSet,
    pub this: WordSet,
    pub into: WordSet,
    pub cause: WordSet,
    pub ago: WordSet,
    pub end: WordSet,
    pub at: WordSet,
    pub minute: WordSet,
    pub hour: WordSet,
    pub day: WordSet,
    pub week: WordSet,
    pub month: WordSet,
    pub working: WordSet,
    pub filler: WordSet,
    pub ordinal: WordSet,
    pub year: WordSet,
    pub loose: WordSet,
    pub weekdays: [WordSet; 7],
    pub months: [WordSet; 12],
    pub numbers: [WordSet; 10],
}

#[derive(Debug, Default, Clone)]
pub struct WordSet {
    whole: Vec<String>,
    beginnings: Vec<String>,
}

impl WordSet {
    pub fn has(&self, word: &str) -> bool {
        self.whole.iter().any(|entry| entry == word)
            || self
                .beginnings
                .iter()
                .any(|entry| word.starts_with(entry.as_str()))
    }

    fn extend<'a>(&mut self, entries: impl IntoIterator<Item = &'a str>) {
        for entry in entries.into_iter().flat_map(|entry| entry.split('|')) {
            let plain: String = entry.chars().filter_map(fold).collect();
            match plain.strip_suffix('*') {
                Some(beginning) => self.beginnings.push(beginning.to_owned()),
                None => self.whole.push(plain),
            }
        }
    }
}

impl Vocabulary {
    /// A word that names an hour in one language and a year in another counts
    /// as the year.
    pub fn with_years_before_hours(mut self) -> Self {
        let year = &self.year;
        self.hour.whole.retain(|word| !year.has(word));
        self
    }

    pub fn add(&mut self, list: &TokenList) {
        let sets = [
            (&mut self.no, &list.no),
            (&mut self.helper, &list.helper),
            (&mut self.small, &list.small),
            (&mut self.purpose, &list.purpose),
            (&mut self.next, &list.next),
            (&mut self.this, &list.this),
            (&mut self.into, &list.into),
            (&mut self.cause, &list.cause),
            (&mut self.ago, &list.ago),
            (&mut self.end, &list.end),
            (&mut self.at, &list.at),
            (&mut self.minute, &list.minute),
            (&mut self.hour, &list.hour),
            (&mut self.day, &list.day),
            (&mut self.week, &list.week),
            (&mut self.month, &list.month),
            (&mut self.working, &list.working),
            (&mut self.filler, &list.filler),
            (&mut self.ordinal, &list.ordinal),
            (&mut self.year, &list.year),
            (&mut self.loose, &list.loose),
        ];
        for (set, entries) in sets {
            set.extend(entries.iter().map(String::as_str));
        }
        let rows = (self.weekdays.iter_mut().zip(&list.weekdays))
            .chain(self.months.iter_mut().zip(&list.months))
            .chain(self.numbers.iter_mut().zip(&list.numbers));
        for (set, entry) in rows {
            set.extend([entry.as_str()]);
        }
    }
}
