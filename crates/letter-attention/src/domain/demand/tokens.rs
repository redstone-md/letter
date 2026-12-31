//! A text as words and sentences, each of which knows its place in the source.

use std::ops::Range;

use super::{elision::parts, fold::fold_into, head::DateOrder};

mod ends;
mod memory;

pub use ends::FullStops;
use ends::{
    address_end, begins_with_month, is_day_and_month, is_greek, is_link, is_short_line, is_tied,
    joins, line_ended, word_end,
};
use memory::Memory;

const LINK: &str = "<link>";
const MAIL: &str = "<mail>";
/// Specification 5.2.
const MAX_SENTENCES: usize = 4_000;

/// One word or sign. `start..end` are bytes of the source.
#[derive(Debug, Clone, Copy)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    folded: usize,
    folded_end: usize,
    pub sentence: usize,
    /// It begins a line that the writer broke himself, or a bracket. That ends
    /// no sentence, because dates and addresses are written so as well.
    pub is_apart: bool,
    /// Only a hyphen or an underscore stands between it and the word before.
    pub is_tied: bool,
}

/// Words `first..=last` of a `Text`, inside one sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub first: usize,
    pub last: usize,
}

impl Span {
    pub fn overlaps(self, other: Self) -> bool {
        self.first <= other.last && other.first <= self.last
    }
}

/// Pieces of one source text as folded words.
#[derive(Debug, Default)]
pub struct Text {
    folded: String,
    tokens: Vec<Token>,
    sentences: Vec<Range<usize>>,
    open: usize,
    is_apart: bool,
    is_tied: bool,
    memory: Memory,
    order: DateOrder,
}

impl Text {
    /// An empty text whose dates are written in this order.
    pub fn in_order(order: DateOrder) -> Self {
        Self {
            order,
            ..Self::default()
        }
    }

    pub fn date_order(&self) -> DateOrder {
        self.order
    }

    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    pub fn word(&self, index: usize) -> Option<&str> {
        let token = self.tokens.get(index)?;
        self.folded.get(token.folded..token.folded_end)
    }

    pub fn sentences(&self) -> usize {
        self.sentences.len()
    }

    /// The words of a sentence; empty when there is no such sentence.
    pub fn sentence(&self, index: usize) -> Range<usize> {
        self.sentences.get(index).cloned().unwrap_or(0..0)
    }

    pub fn sentence_of(&self, span: Span) -> usize {
        self.tokens
            .get(span.first)
            .map_or(0, |token| token.sentence)
    }

    pub fn words(&self) -> impl Iterator<Item = &str> {
        (0..self.tokens.len()).map(|index| self.word(index).unwrap_or_default())
    }

    /// The words that stand on these bytes of the source.
    pub fn span_of(&self, bytes: &Range<usize>) -> Option<Span> {
        let first = self
            .tokens
            .partition_point(|token| token.end <= bytes.start);
        let end = self.tokens.partition_point(|token| token.start < bytes.end);
        (first < end).then(|| Span {
            first,
            last: end - 1,
        })
    }

    /// Bytes of the source.
    pub fn source(&self, span: Span) -> Range<usize> {
        match (self.tokens.get(span.first), self.tokens.get(span.last)) {
            (Some(first), Some(last)) => first.start..last.end,
            _ => 0..0,
        }
    }

    /// Whether a line or a bracket begins behind the first of these words.
    pub fn has_break(&self, span: Span) -> bool {
        let words = self.tokens.get(span.first + 1..=span.last);
        words.is_some_and(|words| words.iter().any(|token| token.is_apart))
    }

    /// The bytes of the source on which a sentence stands.
    pub fn source_of(&self, sentence: usize) -> Range<usize> {
        let words = self.sentence(sentence);
        self.source(Span {
            first: words.start,
            last: words.end.saturating_sub(1),
        })
    }

    /// Reads one more piece of the source, which starts there at `offset`.
    pub fn push(&mut self, piece: &str, offset: usize, stops: &dyn FullStops) {
        let mut at = 0;
        while let Some(next) = piece[at..].chars().next() {
            if self.sentences.len() >= MAX_SENTENCES {
                return;
            }
            at = if next.is_whitespace() {
                self.space(piece, at)
            } else if let Some(end) = address_end(piece, at) {
                let kind = if is_link(&piece[at..]) { LINK } else { MAIL };
                self.add(kind, offset + at..offset + end);
                end
            } else if next.is_alphanumeric() {
                let end = word_end(piece, at);
                let mut start = at;
                self.is_tied = is_tied(piece, at);
                for word in parts(&piece[at..end]) {
                    self.add_word(word, offset + start..offset + start + word.len());
                    start += word.len();
                }
                end
            } else {
                self.sign(piece, at, next, offset, stops)
            };
        }
        self.end_sentence();
    }

    fn add_word(&mut self, word: &str, source: Range<usize>) {
        let at = self.folded.len();
        fold_into(word, &mut self.folded);
        self.close_token(at, source);
    }

    fn add(&mut self, folded: &str, source: Range<usize>) {
        let at = self.folded.len();
        self.folded.push_str(folded);
        self.close_token(at, source);
    }

    /// The new token is what `folded` holds from `at` on.
    fn close_token(&mut self, at: usize, source: Range<usize>) {
        self.tokens.push(Token {
            start: source.start,
            end: source.end,
            folded: at,
            folded_end: self.folded.len(),
            sentence: self.sentences.len(),
            is_apart: std::mem::take(&mut self.is_apart),
            is_tied: std::mem::take(&mut self.is_tied),
        });
    }

    fn end_sentence(&mut self) {
        if self.open < self.tokens.len() {
            self.sentences.push(self.open..self.tokens.len());
            self.open = self.tokens.len();
        }
    }

    /// Passes white space and ends the sentence where the writer ended a line.
    fn space(&mut self, piece: &str, at: usize) -> usize {
        let rest = &piece[at..];
        let length = rest
            .find(|sign: char| !sign.is_whitespace())
            .unwrap_or(rest.len());
        let breaks = rest[..length].matches('\n').count();
        let next = &rest[length..];
        if breaks > 1 || (breaks == 1 && line_ended(piece, at, next)) {
            self.end_sentence();
        } else if breaks == 1 && is_short_line(piece, at) {
            self.is_apart = true;
        }
        at + length
    }

    fn sign(
        &mut self,
        piece: &str,
        at: usize,
        sign: char,
        offset: usize,
        stops: &dyn FullStops,
    ) -> usize {
        let end = at + sign.len_utf8();
        let before = piece[..at].chars().next_back();
        let after = piece[end..].chars().next();
        let folded = match sign {
            '.' | '…' | '。' => ".",
            '?' | '？' | '؟' | '⁇' | '⁉' | '‽' | '\u{37e}' => "?",
            ';' if before.is_some_and(is_greek) => "?",
            '!' | '！' => "!",
            ',' | ';' => ",",
            ':' => ":",
            '%' => "%",
            '#' | '№' => "#",
            '-' | '–' | '—' | '•' | '·' if !joins(before, after) => "-",
            _ => {
                self.is_apart |= sign == '(';
                return end;
            }
        };
        self.add(folded, offset + at..offset + end);
        let closes = matches!(folded, "." | "?" | "!");
        if closes && self.ends_here(folded, &piece[end..], stops) {
            self.end_sentence();
        }
        end
    }

    fn ends_here(&self, sign: &str, rest: &str, stops: &dyn FullStops) -> bool {
        let closing = |sign: char| "\"')»”“*_]".contains(sign);
        let after = rest.trim_start_matches(closing);
        let Some(next) = after.chars().next() else {
            return true;
        };
        if ".?!…".contains(next) {
            return false;
        }
        if !next.is_whitespace() {
            return next.is_uppercase();
        }
        if sign != "." {
            return true;
        }
        let previous = self.tokens.len().checked_sub(2);
        let Some(word) = previous
            .filter(|index| *index >= self.open)
            .and_then(|index| self.word(index))
        else {
            return true;
        };
        let follows = after.trim_start().chars().next();
        if word == "no" && follows.is_some_and(char::is_numeric) {
            return false;
        }
        let is_ordinal = word.len() <= 2 && word.bytes().all(|byte| byte.is_ascii_digit());
        if is_ordinal {
            return follows.is_none_or(char::is_uppercase) && !begins_with_month(after, stops);
        }
        // "The reminder of 14.12. is settled", with the full stop of the month.
        if is_day_and_month(word) && follows.is_some_and(char::is_lowercase) {
            return false;
        }
        // "2027. január 10.": the year stands first in Hungarian.
        let is_year = word.len() == 4 && word.starts_with("20");
        let goes_on = |sign: char| {
            let is_figure = sign.is_ascii_digit() && self.order == DateOrder::YearFirst;
            sign.is_lowercase() || is_figure
        };
        if is_year && follows.is_some_and(goes_on) {
            return false;
        }
        // "12.00 EUR. Paid by card.": short for euro in some languages only.
        if word == "eur" && follows.is_some_and(char::is_uppercase) {
            return true;
        }
        let is_initial = word.chars().count() == 1 && word != "i" && word != "я" && word != "г";
        !(is_initial || stops.is_abbreviation(word))
    }
}
