//! A text as words and sentences, each of which knows its place in the source.

use std::{ops::Range, sync::OnceLock};

use super::{
    fold::{fold, is_dropped},
    index::{WordIds, WordIndex},
};

const LINK: &str = "<link>";
const MAIL: &str = "<mail>";
/// A line shorter than this was ended by its writer, not by wrapping.
const WRAPPED: usize = 45;
/// How far a word is followed to see whether it is an address.
const MAX_ADDRESS: usize = 320;
/// Specification 5.2.
const MAX_SENTENCES: usize = 4_000;
/// A full stop after these ends no sentence.
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "ing", "prof", "nr", "inc", "ltd", "jan", "feb", "aug", "sept", "oct",
    "nov", "dec", "approx", "a.m", "p.m", "cca", "tj", "tzn", "napr", "resp", "ст", "см", "ул",
    "им", "руб", "тел", "вул", "ім", "див", "тис", "тыс", "грн", "напр", "дн", "янв", "фев", "авг",
];

/// One word or sign. `start..end` are bytes of the source.
#[derive(Debug, Clone, Copy)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    folded: usize,
    folded_end: usize,
    pub sentence: usize,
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
    ids: OnceLock<WordIds>,
}

impl Text {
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

    /// Which words of the lists every word is; asked once for each text.
    pub fn ids(&self, index: &WordIndex) -> &WordIds {
        self.ids.get_or_init(|| {
            let mut ids = WordIds::default();
            for token in &self.tokens {
                let word = self.folded.get(token.folded..token.folded_end);
                ids.push(index.ids(word.unwrap_or_default()));
            }
            ids
        })
    }

    /// Bytes of the source.
    pub fn source(&self, span: Span) -> Range<usize> {
        match (self.tokens.get(span.first), self.tokens.get(span.last)) {
            (Some(first), Some(last)) => first.start..last.end,
            _ => 0..0,
        }
    }

    /// Reads one more piece of the source, which starts there at `offset`.
    pub fn push(&mut self, piece: &str, offset: usize) {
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
                self.add_word(&piece[at..end], offset + at..offset + end);
                end
            } else {
                self.sign(piece, at, next, offset)
            };
        }
        self.end_sentence();
    }

    fn add_word(&mut self, word: &str, source: Range<usize>) {
        let folded: String = word.chars().filter_map(fold).collect();
        self.add(&folded, source);
    }

    fn add(&mut self, folded: &str, source: Range<usize>) {
        let at = self.folded.len();
        self.folded.push_str(folded);
        self.tokens.push(Token {
            start: source.start,
            end: source.end,
            folded: at,
            folded_end: self.folded.len(),
            sentence: self.sentences.len(),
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
        if breaks > 1 || (breaks == 1 && self.line_ended(piece, at, next)) {
            self.end_sentence();
        }
        at + length
    }

    fn line_ended(&self, piece: &str, at: usize, next: &str) -> bool {
        let start = piece[..at].rfind('\n').map_or(0, |found| found + 1);
        let line = piece[start..at].trim();
        let Some(first) = next.chars().next() else {
            return true;
        };
        let is_short = line.chars().count() < WRAPPED && !first.is_lowercase();
        is_short || line.ends_with(':') || !first.is_alphanumeric() && !"([\"'«„“*".contains(first)
    }

    fn sign(&mut self, piece: &str, at: usize, sign: char, offset: usize) -> usize {
        let end = at + sign.len_utf8();
        let before = piece[..at].chars().next_back();
        let after = piece[end..].chars().next();
        let folded = match sign {
            '.' | '…' | '。' => ".",
            '?' | '？' | '؟' | '⁇' | '⁉' | '‽' => "?",
            '!' | '！' => "!",
            ',' | ';' => ",",
            ':' => ":",
            '%' => "%",
            '#' | '№' => "#",
            '-' | '–' | '—' | '•' | '·' if !joins(before, after) => "-",
            _ => return end,
        };
        self.add(folded, offset + at..offset + end);
        let closes = matches!(folded, "." | "?" | "!");
        if closes && self.ends_here(folded, &piece[end..]) {
            self.end_sentence();
        }
        end
    }

    fn ends_here(&self, sign: &str, rest: &str) -> bool {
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
            return follows.is_none_or(char::is_uppercase);
        }
        let is_initial = word.chars().count() == 1 && word != "i" && word != "я" && word != "г";
        !(is_initial || ABBREVIATIONS.contains(&word))
    }
}

fn joins(before: Option<char>, after: Option<char>) -> bool {
    let is_word = |sign: Option<char>| sign.is_some_and(char::is_alphanumeric);
    is_word(before) && is_word(after)
}

fn is_link(text: &str) -> bool {
    ["http://", "https://", "www.", "ftp://", "mailto:"]
        .iter()
        .any(|start| {
            text.get(..start.len())
                .is_some_and(|found| found.eq_ignore_ascii_case(start))
        })
}

/// The end of the link or mail address that begins at `at`.
fn address_end(piece: &str, at: usize) -> Option<usize> {
    let rest = &piece[at..];
    let is_end = |sign: char| sign.is_whitespace() || "<>\"«»".contains(sign);
    let trim = |found: &str| {
        found
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '\''])
            .len()
    };
    if is_link(rest) {
        let length = rest.find(is_end).unwrap_or(rest.len());
        return Some(at + trim(&rest[..length]).max(1));
    }
    if !rest.starts_with(char::is_alphanumeric) {
        return None;
    }
    let length = rest
        .char_indices()
        .take(MAX_ADDRESS)
        .find(|(_, sign)| is_end(*sign) || "(),;:".contains(*sign))
        .map_or_else(|| rest.len().min(MAX_ADDRESS), |(index, _)| index);
    let found = rest.get(..length)?;
    let (name, host) = found.split_once('@')?;
    let is_mail = !name.is_empty() && host.starts_with(char::is_alphanumeric);
    is_mail.then(|| at + trim(found))
}

/// Numbers keep the signs inside them ("15.1.2027", "10:30"); a number and
/// the letters after it are two words ("24h").
fn word_end(piece: &str, at: usize) -> usize {
    let rest = &piece[at..];
    let is_number = rest.starts_with(|sign: char| sign.is_ascii_digit());
    let mut signs = rest.char_indices().peekable();
    let mut end = 0;
    while let Some((index, sign)) = signs.next() {
        let next = signs.peek().map(|(_, sign)| *sign);
        let belongs = if is_number {
            sign.is_ascii_digit()
                || ".:/-".contains(sign) && next.is_some_and(|next| next.is_ascii_digit())
        } else {
            sign.is_alphanumeric()
                || is_dropped(sign)
                || "'’ʼ`".contains(sign) && next.is_some_and(char::is_alphabetic)
                || sign == '.' && next.is_some_and(|next| next.is_lowercase() || next.is_numeric())
        };
        if !belongs {
            break;
        }
        end = index + sign.len_utf8();
    }
    at + end.max(1)
}
