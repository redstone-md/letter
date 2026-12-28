//! What a reader sees of a page: its text, links and pictures, and which part
//! of it is a quote or a signature.

mod elements;
mod lexer;
mod style;
mod writer;

use std::collections::HashSet;

use letter_core::{Link, Section};

use self::{
    elements::Elements,
    lexer::{Lexer, Tag, Token, resolve},
    style::Sheet,
    writer::{Break, Writer},
};

const MAX_LINKS: usize = 2000;
const MAX_PICTURES: usize = 2000;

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
                Token::Raw { name, content } if name == "style" => self.sheet.add(content),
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

/// The `cid:` addresses in a page. Both spellings of "@" occur.
pub(super) fn embedded(markup: &str) -> HashSet<String> {
    markup
        .match_indices("cid:")
        .map(|(at, scheme)| {
            let rest = &markup[at + scheme.len()..];
            let end = rest
                .find(|sign: char| "\"'()<> ".contains(sign) || sign.is_ascii_whitespace())
                .unwrap_or(rest.len());
            rest[..end].replace("%40", "@")
        })
        .collect()
}
