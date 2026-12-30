//! A query of the user in the language of the server.

use chrono::{Days, NaiveDate};

use crate::domain::query::{Chip, Content, SearchQuery, Trait};

/// What a server is asked to look for. Limits that it does not know are left
/// out, so it may name more messages than the query wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Criteria {
    pub(super) parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Part {
    /// Words of the protocol; they hold nothing that somebody typed.
    Key(String),
    /// From the user, in any script.
    Text(String),
}

impl Criteria {
    /// For any server (RFC 3501, 6.4.4). `None` when it can check nothing of
    /// the query and would name the whole folder.
    pub fn standard(query: &SearchQuery) -> Option<Self> {
        let mut criteria = Self { parts: Vec::new() };
        for word in &query.words {
            criteria.has("TEXT", word);
        }
        for chip in &query.chips {
            match chip {
                Chip::Case(number) => criteria.has("TEXT", number),
                Chip::From(name) => criteria.names(name, &["FROM"]),
                Chip::To(name) => criteria.names(name, &["OR TO", "CC"]),
                Chip::Person(name) => criteria.names(name, &["OR FROM", "OR TO", "CC"]),
                Chip::Is(Trait::Unread) => criteria.key("UNSEEN"),
                Chip::Is(Trait::OlderUnread) => {
                    criteria.key("UNSEEN");
                    if let Some(started) = query.started {
                        criteria.key(&format!("BEFORE {}", day(later(started.date_naive()))));
                    }
                }
                Chip::Is(Trait::Starred) => criteria.key("FLAGGED"),
                Chip::Before(limit) => criteria.key(&format!("BEFORE {}", day(later(*limit)))),
                Chip::After(limit) => criteria.key(&format!("SINCE {}", day(earlier(*limit)))),
                Chip::Account(_)
                | Chip::Type(_)
                | Chip::Place(_)
                | Chip::Is(Trait::Answered | Trait::Draft)
                | Chip::Has(_)
                | Chip::In(_) => {}
            }
        }
        (!criteria.parts.is_empty()).then_some(criteria)
    }

    pub fn larger_than(bytes: u32) -> Self {
        Self {
            parts: vec![Part::Key(format!("LARGER {bytes}"))],
        }
    }

    /// The search of Gmail (`X-GM-RAW`), which also looks into files.
    pub fn gmail(query: &SearchQuery) -> Option<Self> {
        let mut terms: Vec<String> = query.words.iter().filter_map(|word| raw(word)).collect();
        for chip in &query.chips {
            let names = |name: &str, fields: &[&str]| -> Vec<String> {
                let words = name.split_whitespace().filter_map(raw);
                let one_of = |word: String| {
                    let ways: Vec<String> = fields
                        .iter()
                        .map(|field| format!("{field}:{word}"))
                        .collect();
                    format!("({})", ways.join(" OR "))
                };
                words.map(one_of).collect()
            };
            let raw_day = |day: NaiveDate| day.format("%Y/%m/%d");
            match chip {
                Chip::Case(number) => terms.extend(raw(number)),
                Chip::From(name) => terms.extend(names(name, &["from"])),
                Chip::To(name) => terms.extend(names(name, &["to", "cc"])),
                Chip::Person(name) => terms.extend(names(name, &["from", "to", "cc"])),
                Chip::Is(Trait::Unread) => terms.push("is:unread".into()),
                Chip::Is(Trait::OlderUnread) => {
                    terms.push("is:unread".into());
                    let started = query.started.map(|started| later(started.date_naive()));
                    terms.extend(started.map(|day| format!("before:{}", raw_day(day))));
                }
                Chip::Is(Trait::Starred) => terms.push("is:starred".into()),
                Chip::Has(Content::File) => terms.push("has:attachment".into()),
                Chip::Before(day) => terms.push(format!("before:{}", raw_day(later(*day)))),
                Chip::After(day) => terms.push(format!("after:{}", raw_day(earlier(*day)))),
                Chip::Account(_)
                | Chip::Type(_)
                | Chip::Place(_)
                | Chip::Is(Trait::Answered | Trait::Draft)
                | Chip::Has(_)
                | Chip::In(_) => {}
            }
        }
        (!terms.is_empty()).then(|| Self {
            parts: vec![Part::Key("X-GM-RAW".into()), Part::Text(terms.join(" "))],
        })
    }

    fn key(&mut self, key: &str) {
        self.parts.push(Part::Key(key.to_owned()));
    }

    fn has(&mut self, key: &str, text: &str) {
        let text = clean(text);
        if !text.is_empty() {
            self.key(key);
            self.parts.push(Part::Text(text));
        }
    }

    /// Every word of a name, each in one of the fields.
    fn names(&mut self, name: &str, fields: &[&str]) {
        for word in name.split_whitespace() {
            for field in fields {
                self.has(field, word);
            }
        }
    }
}

/// In quotes, where nothing but a quotation mark has a meaning.
fn raw(word: &str) -> Option<String> {
    let word = clean(&word.replace('"', " "));
    (!word.is_empty()).then(|| format!("\"{word}\""))
}

/// On one line, without signs that end or change a command.
fn clean(text: &str) -> String {
    let text = text.replace(char::is_control, " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The server counts days in a time zone of its own.
fn later(day: NaiveDate) -> NaiveDate {
    day.checked_add_days(Days::new(1)).unwrap_or(day)
}

fn earlier(day: NaiveDate) -> NaiveDate {
    day.checked_sub_days(Days::new(1)).unwrap_or(day)
}

fn day(day: NaiveDate) -> String {
    day.format("%-d-%b-%Y").to_string()
}
