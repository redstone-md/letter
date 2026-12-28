use std::ops::Range;

use letter_accounts::Account;

use super::{Chip, QueryError, QueryErrorKind, SearchQuery, values::reading_of};

impl SearchQuery {
    /// Reads what was typed into the search field. Parts that are no query
    /// come back as errors and limit nothing.
    ///
    /// `field:value` is a chip, a value with spaces stands in quotes, and
    /// everything else is a word. A colon that no value follows, as in "Re:",
    /// or that belongs to a link or a time makes no field.
    pub fn parse(text: &str, accounts: &[Account]) -> (Self, Vec<QueryError>) {
        let mut query = Self::default();
        let mut errors = Vec::new();
        for part in parts(text) {
            match part.read(accounts) {
                Ok(Part::Chip(chip)) if query.chips.contains(&chip) => {}
                Ok(Part::Chip(chip)) => query.chips.push(chip),
                Ok(Part::Word(word)) => query.words.push(word),
                Err(kind) => errors.push(QueryError { at: part.at, kind }),
            }
        }
        (query, errors)
    }

    /// Every chip of the input with the bytes it takes, so that it can be shown
    /// and taken out there.
    pub fn chips_in(text: &str, accounts: &[Account]) -> Vec<(Range<usize>, Chip)> {
        let parts = parts(text).into_iter();
        parts
            .filter_map(|part| match part.read(accounts) {
                Ok(Part::Chip(chip)) => Some((part.at, chip)),
                _ => None,
            })
            .collect()
    }
}

enum Part {
    Chip(Chip),
    Word(String),
}

/// A piece between spaces, as it stands in the input.
struct Piece<'a> {
    at: Range<usize>,
    field: Option<&'a str>,
    value: &'a str,
}

impl Piece<'_> {
    fn read(&self, accounts: &[Account]) -> Result<Part, QueryErrorKind> {
        let value = self.value.trim();
        let Some(field) = self.field else {
            return Ok(Part::Word(value.to_owned()));
        };
        match reading_of(field) {
            Some(_) if value.is_empty() => Err(QueryErrorKind::MissingValue),
            Some(reading) => reading(value, accounts).map(Part::Chip),
            None => Err(QueryErrorKind::UnknownField),
        }
    }
}

fn parts(text: &str) -> Vec<Piece<'_>> {
    let mut parts = Vec::new();
    let mut at = 0;
    while let Some(start) = text[at..].find(|sign: char| !sign.is_whitespace()) {
        let start = at + start;
        let rest = &text[start..];
        let field = field_of(rest);
        let behind = field.map_or(0, |field| field.len() + 1);
        let (value, length) = value_of(&rest[behind..]);
        at = start + behind + length;
        if field.is_some() || !value.trim().is_empty() {
            parts.push(Piece {
                at: start..at,
                field,
                value,
            });
        }
    }
    parts
}

/// The letters before a colon, if the two make a field.
fn field_of(rest: &str) -> Option<&str> {
    let (field, value) = rest.split_once(':')?;
    if field.is_empty() || !field.chars().all(char::is_alphabetic) {
        return None;
    }
    let begins_with = |sign: fn(char) -> bool| value.chars().next().is_none_or(sign);
    let is_answer = begins_with(char::is_whitespace) && reading_of(field).is_none();
    let is_path = value.starts_with(['/', '\\']);
    (!is_answer && !is_path).then_some(field)
}

/// The value and the bytes it takes, with its quotes. A quotation mark that is
/// never closed is an ordinary sign.
fn value_of(rest: &str) -> (&str, usize) {
    if let Some((quoted, _)) = rest
        .strip_prefix('"')
        .and_then(|inside| inside.split_once('"'))
    {
        return (quoted, quoted.len() + 2);
    }
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    (&rest[..end], end)
}
