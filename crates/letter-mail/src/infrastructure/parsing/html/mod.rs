//! What a reader sees of a page: its text, links and pictures, and which part
//! of it is a quote or a signature.

mod elements;
pub(crate) mod lexer;
mod style;
mod writer;

use std::{borrow::Cow, collections::HashSet};

use letter_core::{Link, Section};

use self::{
    elements::Elements,
    lexer::{Lexer, Tag, Token, resolve},
    style::Sheet,
    writer::{Break, Writer},
};

const MAX_LINKS: usize = 2000;
const MAX_PICTURES: usize = 2000;
/// Addresses of embedded pictures that are looked at, and their longest one.
const MAX_EMBEDDED: usize = 10_000;
const MAX_ADDRESS: usize = 500;

/// The visible content of one or more pages that are shown one after another.
#[derive(Debug, Default)]
pub(super) struct VisiblePage {
    pub text: String,
    /// Quotes, signatures and pasted text, as positions in `text`.
    pub marks: Vec<Section>,
    pub links: Vec<Link>,
    pub pictures: Vec<String>,
    /// More text, links or pictures than are examined.
    pub is_cut: bool,
    /// The markup ends inside a tag, comment or style.
    pub is_broken: bool,
}

impl VisiblePage {
    pub fn read(markup: &str) -> Self {
        let seen = Reader::new(false).read(markup);
        if !seen.text.is_empty() {
            return seen;
        }
        // A page that hides all its words is more likely misread than empty.
        let hidden = Reader::new(true).read(markup);
        if hidden.text.is_empty() { seen } else { hidden }
    }
}

struct Reader {
    shows_hidden: bool,
    sheet: Sheet,
    elements: Elements,
    writer: Writer,
    /// The address of the open link, and where its words begin.
    link: Option<(String, usize)>,
    links: Vec<Link>,
    pictures: Vec<String>,
    is_cut: bool,
}

impl Reader {
    fn new(shows_hidden: bool) -> Self {
        Self {
            shows_hidden,
            sheet: Sheet::default(),
            elements: Elements::default(),
            writer: Writer::default(),
            link: None,
            links: Vec::new(),
            pictures: Vec::new(),
            is_cut: false,
        }
    }

    fn read(mut self, markup: &str) -> VisiblePage {
        let mut lexer = Lexer::new(markup);
        while let Some(token) = lexer.next()
            && !self.writer.is_full
        {
            match token {
                Token::Text(text) if self.is_visible() => {
                    let keeps_lines = self.elements.keeps_lines();
                    self.writer.write(&resolve(text, false), keeps_lines);
                }
                Token::Raw {
                    name,
                    media,
                    content,
                } if name == "style" => self.style(media, content),
                Token::Text(_) | Token::Raw { .. } => {}
                Token::Open(tag) => self.open(&tag),
                Token::Close(name) => self.close(&name),
            }
        }
        self.end_link();
        self.elements.close_all(&mut self.writer);
        VisiblePage {
            marks: self.writer.marks,
            is_cut: self.is_cut || self.writer.is_full,
            text: self.writer.text,
            links: self.links,
            pictures: self.pictures,
            is_broken: lexer.is_broken,
        }
    }

    /// A sheet hides elements, and it can also bring words and pictures.
    fn style(&mut self, media: Option<&str>, css: &str) {
        self.sheet.add(media, css);
        for words in style::added_words(css) {
            self.writer.write(&format!(" {words} "), false);
        }
        for source in urls(css) {
            self.picture(source);
        }
    }

    fn is_visible(&self) -> bool {
        self.shows_hidden || self.elements.are_visible()
    }

    fn open(&mut self, tag: &Tag<'_>) {
        self.elements.close_implied(&tag.name, &mut self.writer);
        self.writer.pause(Break::before(&tag.name));
        let is_visible = self.elements.open(tag, &self.sheet, &mut self.writer);
        if !is_visible && !self.shows_hidden {
            return;
        }
        match tag.name.as_str() {
            "a" | "area" => {
                self.end_link();
                if let Some(target) = tag.attribute("href").filter(|target| leads_away(target)) {
                    let target = target.trim().to_owned();
                    self.link = Some((target, self.writer.text.len()));
                }
                if tag.name == "area" {
                    self.end_link();
                }
            }
            "img" => {
                if let Some(source) = tag.attribute("src") {
                    self.picture(source.trim());
                }
                if let Some(words) = tag.attribute("alt").filter(|words| is_description(words)) {
                    // Pictures are blocked at first, so the reader sees this.
                    self.writer.write(&format!(" {words} "), false);
                }
                self.sources(tag);
            }
            "source" => self.sources(tag),
            "video" => {
                if let Some(source) = tag.attribute("poster") {
                    self.picture(source.trim());
                }
            }
            "input" => {
                if let Some(words) = field_words(tag) {
                    self.writer.write(&format!(" {words} "), false);
                }
            }
            _ => {}
        }
        if let Some(source) = tag.attribute("background") {
            self.picture(source.trim());
        }
        if let Some(style) = tag.attribute("style") {
            for source in urls(&style) {
                self.picture(source);
            }
        }
    }

    fn close(&mut self, name: &str) {
        if name == "a" {
            self.end_link();
        }
        self.elements.close(name, &mut self.writer);
        self.writer.pause(Break::before(name));
    }

    fn end_link(&mut self) {
        let Some((target, start)) = self.link.take() else {
            return;
        };
        if self.links.len() == MAX_LINKS {
            self.is_cut = true;
            return;
        }
        let words = self.writer.text.get(start..).unwrap_or_default();
        self.links.push(Link {
            target: super::links::shortened(&target),
            label: super::links::label(words),
        });
    }

    /// The other sizes of a picture may be other pictures.
    fn sources(&mut self, tag: &Tag<'_>) {
        let list = tag.attribute("srcset").unwrap_or_default();
        for source in list.split(", ") {
            self.picture(source.split_whitespace().next().unwrap_or_default());
        }
    }

    fn picture(&mut self, source: &str) {
        if source.is_empty() {
            return;
        }
        if self.pictures.len() == MAX_PICTURES {
            self.is_cut = true;
            return;
        }
        self.pictures.push(super::links::shortened(source));
    }
}

/// A link within the page leads nowhere.
fn leads_away(target: &str) -> bool {
    let target = target.trim();
    !target.is_empty() && !target.starts_with('#')
}

/// The words on a button or in an empty field.
fn field_words<'t>(tag: &'t Tag<'_>) -> Option<Cow<'t, str>> {
    let kind = tag.attribute("type").unwrap_or_default();
    let has_no_words = ["hidden", "checkbox", "radio", "image", "password"];
    if has_no_words.iter().any(|it| kind.eq_ignore_ascii_case(it)) {
        return None;
    }
    let value = tag.attribute("value").filter(|words| !words.is_empty());
    value.or_else(|| tag.attribute("placeholder"))
}

/// Some programs put the name of the file there.
fn is_description(words: &str) -> bool {
    let words = words.trim();
    !words.is_empty() && (words.contains(' ') || !words.contains('.'))
}

fn urls(style: &str) -> impl Iterator<Item = &str> {
    style.split("url(").skip(1).filter_map(|rest| {
        let (source, _) = rest.split_once(')')?;
        Some(source.trim_matches(['"', '\'', ' ']))
    })
}

/// The names of the pictures that a page takes from its own message. Both
/// spellings of "@" occur.
pub(crate) fn embedded(markup: &str) -> HashSet<String> {
    embedded_addresses(markup)
        .map(|(_, address)| address.replace("%40", "@"))
        .collect()
}

/// What follows each `cid:` in a page, and where it stands. An address without
/// an end is left out, so that a page full of them costs little.
pub(crate) fn embedded_addresses(markup: &str) -> impl Iterator<Item = (usize, &str)> {
    markup
        .match_indices("cid:")
        .take(MAX_EMBEDDED)
        .filter_map(|(at, scheme)| {
            let start = at + scheme.len();
            let rest = &markup[start..];
            let mut near = rest.bytes().take(MAX_ADDRESS + 1);
            let end =
                near.position(|sign| b"\"'()<>".contains(&sign) || sign.is_ascii_whitespace());
            let end = end.or((rest.len() <= MAX_ADDRESS).then_some(rest.len()))?;
            Some((start, &rest[..end]))
        })
}
