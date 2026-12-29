//! What a reader sees of a page: its text, links and pictures, and which part
//! of it is a quote or a signature.

mod addresses;
mod elements;
pub(crate) mod lexer;
mod style;
mod writer;

use std::borrow::Cow;

use letter_core::{Link, Section};

pub(crate) use self::addresses::{embedded, embedded_addresses};
use self::{
    addresses::urls,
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
    /// It has a drawing, a page of its own or a closed section, so that the
    /// words are not all that a reader sees, or are more than that.
    pub is_uncertain: bool,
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
    is_uncertain: bool,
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
            is_uncertain: false,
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
                Token::Raw { tag, content } => self.raw(&tag, content),
                Token::Text(_) => {}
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
            is_uncertain: self.is_uncertain,
        }
    }

    fn raw(&mut self, tag: &Tag<'_>, content: &str) {
        match tag.name.as_str() {
            "style" => self.style(tag.written("media"), content),
            "iframe" => {
                self.open(tag);
                self.close(&tag.name);
            }
            name @ ("textarea" | "xmp") => {
                self.open(tag);
                if self.is_visible() {
                    let words = match name {
                        "textarea" => resolve(content, false),
                        _ => Cow::Borrowed(content),
                    };
                    self.writer.write(&words, true);
                }
                self.close(name);
            }
            _ => {}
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
                self.load(tag, "src");
                if let Some(words) = tag.attribute("alt").filter(|words| is_description(words)) {
                    // Pictures are blocked at first, so the reader sees this.
                    self.writer.write(&format!(" {words} "), false);
                }
                self.sources(tag);
            }
            "source" => self.sources(tag),
            "iframe" | "embed" => {
                self.is_uncertain |= tag.attribute("srcdoc").is_some();
                self.load(tag, "src");
            }
            "object" => self.load(tag, "data"),
            // Those of a drawing.
            "image" => {
                self.load(tag, "href");
                self.load(tag, "xlink:href");
            }
            "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "use" => {
                self.is_uncertain = true;
            }
            // Many programs show what is inside all the same.
            "details" => self.is_uncertain |= tag.attribute("open").is_none(),
            "form" => {
                if let Some(target) = tag.attribute("action").filter(|target| leads_away(target)) {
                    self.add_link(target.trim(), "");
                }
            }
            "video" => self.load(tag, "poster"),
            "input" => {
                if let Some(words) = field_words(tag) {
                    self.writer.write(&format!(" {words} "), false);
                }
            }
            _ => {}
        }
        self.load(tag, "background");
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
        let words = self.writer.text.get(start..).unwrap_or_default();
        let label = super::links::label(words);
        self.add_link(&target, &label);
    }

    fn add_link(&mut self, target: &str, label: &str) {
        if self.links.len() == MAX_LINKS {
            self.is_cut = true;
            return;
        }
        self.links.push(Link {
            target: super::links::shortened(target),
            label: label.to_owned(),
        });
    }

    fn load(&mut self, tag: &Tag<'_>, attribute: &str) {
        if let Some(source) = tag.attribute(attribute) {
            self.picture(source.trim());
        }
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
