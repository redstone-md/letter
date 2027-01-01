//! Single words that are asked one at a time: numbers, months, "not".

use std::{collections::BTreeMap, sync::Arc};

use serde::Deserialize;

use super::{
    fold::plain,
    pattern::Sets,
    spelling::{Initials, Spelling},
};

macro_rules! word_sets {
    ($($name:ident),* $(,)?) => {
        /// `[tokens]` of a pack, as it is written.
        #[derive(Debug, Default, Deserialize)]
        #[serde(deny_unknown_fields, default)]
        pub struct TokenList {
            $(pub $name: Vec<String>,)*
            /// `"24" = "ctyriadvacet*"`, for numbers above ten.
            pub more_numbers: BTreeMap<u32, String>,
            pub weekdays: Vec<String>,
            pub months: Vec<String>,
            pub numbers: Vec<String>,
            /// The hours from one to twelve where a clock names them otherwise
            /// than a count: Czech "půl páté".
            pub hours: Vec<String>,
        }

        /// The single words of one pack.
        #[derive(Debug, Default)]
        pub struct Words {
            $(pub $name: Arc<Entries>,)*
            more_numbers: Vec<(u32, Arc<Entries>)>,
            weekdays: [Arc<Entries>; 7],
            months: [Arc<Entries>; 12],
            numbers: [Arc<Entries>; 10],
            hours: [Arc<Entries>; 12],
        }

        /// The single words of all packs that read a mail.
        #[derive(Debug, Default, Clone)]
        pub struct Vocabulary {
            $(pub $name: WordSet,)*
            pub more_numbers: Vec<(u32, Arc<Entries>)>,
            pub weekdays: [WordSet; 7],
            pub months: [WordSet; 12],
            pub numbers: [WordSet; 10],
            pub hours: [WordSet; 12],
            /// The months in the language of the mail, where that is known.
            own_months: Option<[Arc<Entries>; 12]>,
        }

        impl TokenList {
            /// The names of the simple lists with their entries.
            pub fn lists(&self) -> Vec<(&'static str, &[String])> {
                vec![
                    $((stringify!($name), self.$name.as_slice()),)*
                    ("weekdays", &self.weekdays),
                    ("months", &self.months),
                    ("numbers", &self.numbers),
                    ("hours", &self.hours),
                ]
            }
        }

        impl Words {
            pub fn new(list: &TokenList, writing: &Writing<'_>) -> Self {
                let row = |row: &[String], at: usize| {
                    Arc::new(writing.entries(row.get(at).map(String::as_str)))
                };
                Self {
                    $($name: Arc::new(writing.entries(list.$name.iter().map(String::as_str))),)*
                    more_numbers: list
                        .more_numbers
                        .iter()
                        .map(|(number, entry)| {
                            (*number, Arc::new(writing.entries([entry.as_str()])))
                        })
                        .collect(),
                    weekdays: std::array::from_fn(|at| row(&list.weekdays, at)),
                    months: std::array::from_fn(|at| row(&list.months, at)),
                    numbers: std::array::from_fn(|at| row(&list.numbers, at)),
                    hours: std::array::from_fn(|at| row(&list.hours, at)),
                }
            }
        }

        impl Vocabulary {
            /// `may_deny` says whether its "not" counts.
            pub fn add(&mut self, words: &Words, may_deny: bool) {
                let denying = (!may_deny).then(|| self.no.clone());
                $(self.$name.add(&words.$name);)*
                self.more_numbers.extend(words.more_numbers.iter().cloned());
                let rows = (self.weekdays.iter_mut().zip(&words.weekdays))
                    .chain(self.months.iter_mut().zip(&words.months))
                    .chain(self.numbers.iter_mut().zip(&words.numbers))
                    .chain(self.hours.iter_mut().zip(&words.hours));
                for (set, entries) in rows {
                    set.add(entries);
                }
                if let Some(no) = denying {
                    self.no = no;
                }
            }

            /// The mail is in this language. There some words name a year and
            /// therefore no hour, the Russian "1 год" and the Ukrainian, and a
            /// month has the name that this language gives it.
            pub fn prefer(&mut self, words: &Words) {
                self.hour.except = Some(Arc::clone(&words.year));
                self.own_months = Some(words.months.clone());
            }

            /// The month of this name, and another one that has the same name in
            /// a language that may be meant: "listopad" is October in Croatian
            /// and November in Czech.
            pub fn month(&self, word: &str) -> Option<(u32, Option<u32>)> {
                let mut own = self.own_months.iter().flatten().zip(1..);
                if let Some((_, month)) = own.find(|(names, _)| names.has(word)) {
                    return Some((month, None));
                }
                let mut named = self.months.iter().zip(1..);
                let mut next = || named.find(|(names, _)| names.has(word)).map(|(_, month)| month);
                Some((next()?, next()))
            }
        }
    };
}

word_sets! {
    no, helper, joining, small, purpose, next, this, into, cause, ago, end, at, minute, hour, day, week,
    month, working, filler, ordinal, year, loose, tens, noon, before_noon, after_noon, day_mark,
    bare_day, through, half_to, half_past, half_behind, numbering, no_weekday, not_by, price, leads_to_day, by_endings, abbreviations,
    alarm, counted, subject, lasted, linking, costs, alarming, look,
}

/// The entries of one list.
#[derive(Debug, Default)]
pub struct Entries {
    whole: Vec<Box<str>>,
    beginnings: Vec<Box<str>>,
    endings: Vec<Box<str>>,
}

/// Letters that a word may begin and end with, one bit for several of them:
/// most words are in no list, and this says so without a search.
#[derive(Debug, Default, Clone, Copy)]
struct Edges {
    first: u64,
    last: u64,
}

/// One list in all packs that read a mail.
#[derive(Debug, Default, Clone)]
pub struct WordSet {
    parts: Vec<Arc<Entries>>,
    edges: Edges,
    except: Option<Arc<Entries>>,
}

/// How a pack writes its words.
pub struct Writing<'a> {
    pub endings: &'a Sets,
    pub spelling: &'a Spelling,
    pub initials: &'a Initials,
}

impl WordSet {
    pub fn has(&self, word: &str) -> bool {
        self.edges.allow(word)
            && self.parts.iter().any(|entries| entries.has(word))
            && !self.except.as_ref().is_some_and(|except| except.has(word))
    }

    /// Whether `word` is an entry itself, not only begins like one.
    pub fn has_whole(&self, word: &str) -> bool {
        self.parts.iter().any(|entries| entries.has_whole(word))
    }

    /// Whether `word` ends with one of the entries and is more than it.
    pub fn is_end_of(&self, word: &str) -> bool {
        let mut entries = self.parts.iter().flat_map(|entries| &entries.whole);
        entries.any(|entry| word.len() > entry.len() && word.ends_with(&**entry))
    }

    /// Whether `word` is an entry of `beginnings` and then one of these.
    pub fn has_end_of(&self, word: &str, beginnings: &Self) -> bool {
        let mut beginnings = beginnings.parts.iter().flat_map(|entries| &entries.whole);
        beginnings.any(|beginning| {
            let rest = word.strip_prefix(&**beginning);
            rest.is_some_and(|rest| self.has(rest))
        })
    }

    fn add(&mut self, entries: &Arc<Entries>) {
        if !entries.is_empty() {
            let edges = entries.edges();
            self.edges.first |= edges.first;
            self.edges.last |= edges.last;
            self.parts.push(Arc::clone(entries));
        }
    }
}

impl Edges {
    fn bit(letter: Option<char>) -> u64 {
        letter.map_or(0, |letter| 1 << (u32::from(letter) % 64))
    }

    fn allow(self, word: &str) -> bool {
        self.first & Self::bit(word.chars().next()) != 0
            || self.last & Self::bit(word.chars().next_back()) != 0
    }
}

impl Entries {
    fn edges(&self) -> Edges {
        let mut edges = Edges::default();
        for entry in self.whole.iter().chain(&self.beginnings) {
            edges.first |= Edges::bit(entry.chars().next());
        }
        for entry in &self.endings {
            edges.last |= Edges::bit(entry.chars().next_back());
        }
        edges
    }

    pub fn has(&self, word: &str) -> bool {
        self.has_whole(word)
            || self
                .beginnings
                .iter()
                .any(|entry| word.starts_with(&**entry))
            || self.endings.iter().any(|entry| word.ends_with(&**entry))
    }

    fn has_whole(&self, word: &str) -> bool {
        self.whole
            .binary_search_by(|entry| (**entry).cmp(word))
            .is_ok()
    }

    fn is_empty(&self) -> bool {
        self.whole.is_empty() && self.beginnings.is_empty() && self.endings.is_empty()
    }
}

impl Writing<'_> {
    /// Reads `word|word*|*word|stem<endings>`. Mistakes are found by the check
    /// of a pack; here an unknown name only adds nothing.
    fn entries<'a>(&self, written: impl IntoIterator<Item = &'a str>) -> Entries {
        let mut entries = Entries::default();
        for entry in written.into_iter().flat_map(|entry| entry.split('|')) {
            if let Some((stem, name)) = entry.split_once('<') {
                let known = self.endings.get(name.trim_end_matches('>'));
                for ending in known.into_iter().flatten() {
                    self.add(&format!("{stem}{ending}"), true, &mut entries.whole);
                }
            } else if let Some(beginning) = entry.strip_suffix('*') {
                self.add(beginning, true, &mut entries.beginnings);
            } else if let Some(ending) = entry.strip_prefix('*') {
                self.add(ending, false, &mut entries.endings);
            } else {
                self.add(entry, true, &mut entries.whole);
            }
        }
        entries.whole.sort_unstable();
        entries.whole.dedup();
        entries
    }

    fn add(&self, word: &str, begins: bool, known: &mut Vec<Box<str>>) {
        let own = plain(word);
        if own.is_empty() {
            return;
        }
        known.push(own.into());
        let forms = self.spelling.forms(self.initials, word, begins);
        known.extend(forms.into_iter().map(Box::from));
    }
}
