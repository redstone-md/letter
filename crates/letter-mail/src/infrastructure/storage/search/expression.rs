//! Queries in the language of FTS5. Everything that was typed stands in
//! quotes, so it can never be read as syntax.

use super::letters::{fold, words};

/// Shorter words are not completed in the texts: too many words begin with the
/// same letters, and an index for them would double the size of the search.
const COMPLETED_LENGTH: usize = 4;

/// Where the words of a query may stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Columns {
    /// Everything that a reader sees.
    All,
    Sender,
    Recipients,
    People,
    Files,
}

impl Columns {
    fn filter(self) -> &'static str {
        match self {
            Self::All => "- {marks}",
            Self::Sender => "{sender}",
            Self::Recipients => "{recipients}",
            Self::People => "{sender recipients}",
            Self::Files => "{files}",
        }
    }
}

/// One word, or several that follow one another, with other spellings of it.
#[derive(Debug, Clone)]
pub(super) struct Term {
    /// As it was typed.
    pub typed: String,
    folded: String,
    pub others: Vec<String>,
    /// Longer words that begin with it are not meant.
    pub is_whole: bool,
}

impl Term {
    /// `None` when there is nothing in it that the index knows.
    pub fn new(typed: &str) -> Option<Self> {
        let folded = fold(typed).into_owned();
        words(&folded).next()?;
        Some(Self {
            typed: typed.to_owned(),
            folded,
            others: Vec::new(),
            is_whole: false,
        })
    }

    /// The word, when it is only one.
    pub fn single(&self) -> Option<&str> {
        let mut words = words(&self.folded);
        words.next().filter(|_| words.next().is_none())
    }

    /// An address is no name of a file, and it need not be completed in texts:
    /// every message has words that begin like its end.
    pub fn is_address(&self) -> bool {
        self.folded.contains('@')
    }

    /// Whether a text has it, also as the beginning of a longer word.
    pub fn stands_in(&self, text: &str) -> bool {
        let folded = fold(text);
        let text: Vec<&str> = words(&folded).collect();
        self.spellings().any(|spelling| {
            let wanted: Vec<&str> = words(spelling).collect();
            let Some((last, first)) = wanted.split_last() else {
                return false;
            };
            text.windows(wanted.len())
                .any(|found| found.starts_with(first) && found[first.len()].starts_with(last))
        })
    }

    fn spellings(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.folded.as_str()).chain(self.others.iter().map(String::as_str))
    }

    /// The word as it stands, wherever a reader sees it.
    pub fn whole(&self) -> String {
        whole(&self.folded)
    }

    /// `is_short_completed` is for the index that can do it.
    fn expression(&self, is_short_completed: bool) -> String {
        any(self.spellings().map(|spelling| {
            let length: usize = words(spelling).map(|word| word.chars().count()).sum();
            let is_completed = !self.is_whole
                && (is_short_completed || (length >= COMPLETED_LENGTH && !self.is_address()));
            let star = if is_completed { "*" } else { "" };
            format!("{}{star}", quoted(spelling))
        }))
    }
}

/// All of the terms, in these columns.
pub(super) fn terms(terms: &[Term], columns: Columns, is_short_completed: bool) -> Option<String> {
    let all = terms
        .iter()
        .map(|term| term.expression(is_short_completed))
        .collect::<Vec<_>>();
    (!all.is_empty()).then(|| format!("{} : ({})", columns.filter(), all.join(" AND ")))
}

/// A folded word as it stands, wherever a reader sees it.
pub(super) fn whole(word: &str) -> String {
    format!("{} : {}", Columns::All.filter(), quoted(word))
}

/// One of the marks.
pub(super) fn marks(marks: &[String]) -> String {
    format!("{{marks}} : {}", any(marks.iter().map(|mark| quoted(mark))))
}

/// A number as a whole, also when letters and digits in it are written
/// together: "HN-4711" and "HN4711" are one ticket.
pub(super) fn number(typed: &str) -> Option<String> {
    let folded = fold(typed);
    let parts: Vec<String> = words(&folded).flat_map(by_kind).collect();
    if parts.is_empty() {
        return None;
    }
    let spellings = [folded.to_string(), parts.join(" "), parts.concat()];
    let phrases = any(spellings.iter().map(|spelling| quoted(spelling)));
    Some(format!("{} : {phrases}", Columns::All.filter()))
}

/// Letters and digits apart.
fn by_kind(word: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut was_digit = None;
    for sign in word.chars() {
        let is_digit = sign.is_numeric();
        match parts.last_mut().filter(|_| was_digit == Some(is_digit)) {
            Some(part) => part.push(sign),
            None => parts.push(sign.to_string()),
        }
        was_digit = Some(is_digit);
    }
    parts
}

fn any(phrases: impl Iterator<Item = String>) -> String {
    let mut phrases: Vec<String> = phrases.collect();
    phrases.dedup();
    format!("({})", phrases.join(" OR "))
}

/// A NUL would end the expression for SQLite.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\0', " ").replace('"', "\"\""))
}
