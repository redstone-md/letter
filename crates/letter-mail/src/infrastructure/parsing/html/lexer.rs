//! Splits a page into tags and text, in time that grows with its length only.
//!
//! A tree builder repairs broken nesting by searching the open elements again
//! for every tag. A page of a megabyte with nothing but open tags would keep it
//! busy for minutes, so mail is read without a tree.

use std::borrow::Cow;

use mail_parser::add_html_token;

/// Elements whose content is not markup and not shown.
const RAW_ELEMENTS: &[&str] = &[
    "style", "script", "title", "textarea", "xmp", "iframe", "noembed", "noframes",
];
/// References that browsers also accept without a semicolon.
const LOOSE_REFERENCES: &[&str] = &["nbsp", "amp", "lt", "gt", "quot", "copy", "reg"];
const MAX_REFERENCE: usize = 32;
const MAX_ATTRIBUTES: usize = 64;
/// More than this behind a tag or comment without an end was meant to be read.
const TOLERATED: usize = 200;

pub(crate) enum Token<'p> {
    Text(&'p str),
    Open(Tag<'p>),
    Close(String),
    Raw {
        name: String,
        /// Where a style applies, as it stands in the page.
        media: Option<&'p str>,
        content: &'p str,
    },
}

pub(crate) struct Tag<'p> {
    pub name: String,
    attributes: Vec<(&'p str, &'p str)>,
}

impl<'p> Tag<'p> {
    /// The value with its references resolved. The first of two counts.
    pub fn attribute(&self, name: &str) -> Option<Cow<'p, str>> {
        self.attributes
            .iter()
            .find(|(given, _)| given.eq_ignore_ascii_case(name))
            .map(|(_, value)| resolve(value, true))
    }

    /// Names and values as they stand in the page.
    pub fn attributes(&self) -> impl Iterator<Item = (&'p str, &'p str)> {
        self.attributes.iter().copied()
    }
}

pub(crate) struct Lexer<'p> {
    rest: &'p str,
    /// A tag, comment or style without an end swallowed part of the page.
    pub is_broken: bool,
}

impl<'p> Lexer<'p> {
    pub fn new(page: &'p str) -> Self {
        Self {
            rest: page,
            is_broken: false,
        }
    }

    fn give_up(&mut self) {
        self.is_broken |= self.rest.len() > TOLERATED;
        self.rest = "";
    }

    fn skip_past(&mut self, end: &str) {
        match self.rest.find(end) {
            Some(at) => self.rest = &self.rest[at + end.len()..],
            None => self.give_up(),
        }
    }

    fn comment(&mut self) {
        self.rest = &self.rest["<!--".len()..];
        for empty in [">", "->"] {
            if let Some(rest) = self.rest.strip_prefix(empty) {
                self.rest = rest;
                return;
            }
        }
        // Browsers end it at both; what follows can be seen.
        let ends = ["-->", "--!>"];
        let found = (0..self.rest.len()).find_map(|at| {
            let rest = self.rest.as_bytes().get(at..)?;
            let end = ends.iter().find(|end| rest.starts_with(end.as_bytes()))?;
            Some(at + end.len())
        });
        match found {
            Some(end) => self.rest = &self.rest[end..],
            None => self.give_up(),
        }
    }

    fn text(&mut self) -> Token<'p> {
        // The first sign belongs to the text, also when it is "<".
        let first = self.rest.chars().next().map_or(0, char::len_utf8);
        let end = self.rest[first..]
            .find('<')
            .map_or(self.rest.len(), |at| at + first);
        let (text, rest) = self.rest.split_at(end);
        self.rest = rest;
        Token::Text(text)
    }

    fn name(&mut self) -> String {
        let end = self
            .rest
            .find(|sign: char| sign.is_ascii_whitespace() || sign == '/' || sign == '>')
            .unwrap_or(self.rest.len());
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest;
        name.to_ascii_lowercase()
    }

    fn open(&mut self) -> Option<Token<'p>> {
        self.rest = &self.rest[1..];
        let before = self.rest.len();
        let name = self.name();
        let mut attributes = Vec::new();
        loop {
            self.rest = self
                .rest
                .trim_start_matches(|sign: char| sign.is_ascii_whitespace() || sign == '/');
            if let Some(rest) = self.rest.strip_prefix('>') {
                self.rest = rest;
                break;
            }
            if self.rest.is_empty() {
                self.is_broken |= before > TOLERATED;
                return None;
            }
            let attribute = self.attribute();
            if attributes.len() < MAX_ATTRIBUTES {
                attributes.push(attribute);
            }
        }
        if RAW_ELEMENTS.contains(&name.as_str()) {
            let content = self.raw_content(&name);
            let media = attributes
                .iter()
                .find(|(given, _)| given.eq_ignore_ascii_case("media"))
                .map(|(_, value)| *value);
            return Some(Token::Raw {
                name,
                media,
                content,
            });
        }
        Some(Token::Open(Tag { name, attributes }))
    }

    fn attribute(&mut self) -> (&'p str, &'p str) {
        // An equals sign at the start belongs to the name.
        let first = self.rest.chars().next().map_or(0, char::len_utf8);
        let end = self.rest[first..]
            .find(|sign: char| sign.is_ascii_whitespace() || "=/>".contains(sign))
            .map_or(self.rest.len(), |at| at + first);
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest.trim_ascii_start();
        let Some(value) = self.rest.strip_prefix('=') else {
            return (name, "");
        };
        let value = value.trim_ascii_start();
        for quote in ['"', '\''] {
            if let Some(value) = value.strip_prefix(quote) {
                let (value, rest) = value.split_once(quote).unwrap_or((value, ""));
                self.rest = rest;
                return (name, value);
            }
        }
        let end = value
            .find(|sign: char| sign.is_ascii_whitespace() || sign == '>')
            .unwrap_or(value.len());
        let (value, rest) = value.split_at(end);
        self.rest = rest;
        (name, value)
    }

    fn raw_content(&mut self, name: &str) -> &'p str {
        let all = self.rest;
        for (at, _) in all.match_indices("</") {
            let after = &all.as_bytes()[at + 2..];
            let is_end = after
                .get(..name.len())
                .is_some_and(|given| given.eq_ignore_ascii_case(name.as_bytes()))
                && after
                    .get(name.len())
                    .is_none_or(|sign| sign.is_ascii_whitespace() || b"/>".contains(sign));
            if is_end {
                self.rest = &all[at..];
                self.skip_past(">");
                return &all[..at];
            }
        }
        self.give_up();
        all
    }
}

impl<'p> Iterator for Lexer<'p> {
    type Item = Token<'p>;

    fn next(&mut self) -> Option<Token<'p>> {
        while !self.rest.is_empty() {
            let bytes = self.rest.as_bytes();
            if bytes[0] != b'<' {
                return Some(self.text());
            }
            match (bytes.get(1), bytes.get(2)) {
                (Some(sign), _) if sign.is_ascii_alphabetic() => return self.open(),
                (Some(b'/'), Some(sign)) if sign.is_ascii_alphabetic() => {
                    self.rest = &self.rest[2..];
                    let name = self.name();
                    self.skip_past(">");
                    return Some(Token::Close(name));
                }
                (Some(b'!'), _) if self.rest.starts_with("<!--") => self.comment(),
                (Some(b'/' | b'!' | b'?'), _) => self.skip_past(">"),
                _ => return Some(self.text()),
            }
        }
        None
    }
}

/// Resolves references such as `&amp;` and `&#1072;`.
pub(super) fn resolve(text: &str, is_attribute: bool) -> Cow<'_, str> {
    let Some(first) = text.find('&') else {
        return Cow::Borrowed(text);
    };
    let mut result = String::with_capacity(text.len());
    let (before, mut rest) = text.split_at(first);
    result.push_str(before);
    while let Some(after) = rest.strip_prefix('&') {
        let end = after
            .bytes()
            .take(MAX_REFERENCE)
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'#')
            .count();
        let name = &after[..end];
        let has_end = after[end..].starts_with(';');
        // In an address, "&copy=2" is a parameter.
        let is_loose = !is_attribute && (LOOSE_REFERENCES.contains(&name) || name.starts_with('#'));
        rest = after;
        result.push('&');
        if has_end || is_loose {
            let token = format!("&{name};");
            let start = result.len() - 1;
            result.truncate(start);
            add_html_token(&mut result, token.as_bytes(), false);
            if result[start..] == token {
                result.truncate(start + 1);
            } else {
                rest = &after[end + usize::from(has_end)..];
            }
        }
        let next = rest.find('&').unwrap_or(rest.len());
        result.push_str(&rest[..next]);
        rest = &rest[next..];
    }
    Cow::Owned(result)
}
