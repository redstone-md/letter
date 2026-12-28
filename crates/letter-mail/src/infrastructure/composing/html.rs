//! Pages as pieces of a bigger page.

use std::{borrow::Cow, collections::HashMap};

use super::look::{harmless, is_remote, scoped};
use crate::infrastructure::parsing::html::lexer::{Lexer, Tag, Token, resolve};

/// The page around the pieces is ours, and nothing in mail runs programs.
const DROPPED: &[&str] = &[
    "html",
    "head",
    "meta",
    "base",
    "link",
    "object",
    "embed",
    "applet",
    "frameset",
    "frame",
    "plaintext",
    "noscript",
];
/// They need no closing tag, or a page is complete without it.
const UNCLOSED: &[&str] = &[
    "area", "br", "col", "hr", "img", "input", "param", "source", "track", "wbr", "p", "li", "dt",
    "dd", "tr", "td", "th", "thead", "tbody", "tfoot", "colgroup", "caption", "option", "optgroup",
];
/// Attributes that move from the body of a page to the element in its place.
const OF_THE_BODY: &[&str] = &["class", "id", "dir", "lang"];
/// Attributes with an address that a mail program loads by itself.
const LOADED: &[&str] = &["src", "background", "poster", "data", "lowsrc", "dynsrc"];
const TAB: &str = "&nbsp;&nbsp;&nbsp;&nbsp;";

/// A part of a page that can stand between others: it closes what it opens and
/// nothing else, and its styles are apart, because some programs read them
/// only at the top.
#[derive(Default)]
pub(super) struct Fragment {
    pub styles: String,
    pub markup: String,
}

impl Fragment {
    pub fn of_text(text: &str) -> Self {
        let lines: Vec<String> = text.lines().map(line).collect();
        Self {
            styles: String::new(),
            markup: lines.join("<br>\n"),
        }
    }

    /// A page that was written here.
    pub fn of_page(page: &str) -> Self {
        Self::read(page, Writer::default())
    }

    /// The page of another message. It keeps to its place, and it loads nothing
    /// that does not travel with it: such pictures tell their author who reads
    /// the answer. Their description takes their place.
    pub fn of_original(page: &str) -> Self {
        let writer = Writer {
            is_original: true,
            ..Writer::default()
        };
        Self::read(page, writer)
    }

    fn read(page: &str, mut writer: Writer) -> Self {
        for token in Lexer::new(page) {
            match token {
                // A sign left alone could join with what follows to a tag.
                Token::Text(text) => writer.markup.push_str(&text.replace('<', "&lt;")),
                Token::Raw {
                    name,
                    media,
                    content,
                } if name == "style" => writer.style(media, content),
                Token::Raw { .. } => {}
                Token::Open(tag) => writer.open(&tag),
                Token::Close(name) => writer.close(&name),
            }
        }
        writer.finish()
    }
}

#[derive(Default)]
struct Writer {
    styles: String,
    markup: String,
    /// Elements by name: when the first one was opened, and how many are open.
    open: HashMap<String, (usize, usize)>,
    has_body: bool,
    is_original: bool,
}

impl Writer {
    fn style(&mut self, media: Option<&str>, rules: &str) {
        let rules = if self.is_original {
            Cow::Owned(scoped(rules))
        } else {
            Cow::Borrowed(rules)
        };
        self.styles.push_str("<style");
        // A style for paper would change the page on the screen.
        if let Some(media) = media {
            write_attribute(&mut self.styles, "media", media);
        }
        self.styles.push('>');
        self.styles.push_str(&rules);
        self.styles.push_str("</style>\n");
    }

    fn open(&mut self, tag: &Tag<'_>) {
        let name = tag.name.as_str();
        if name == "body" {
            self.body(tag);
            return;
        }
        if DROPPED.contains(&name) || !is_name(name) {
            return;
        }
        if name == "img" && self.is_original && tag.attribute("src").is_none_or(|it| is_remote(&it))
        {
            let words = tag.attribute("alt").unwrap_or_default();
            self.markup.push_str(&line(words.trim()));
            return;
        }
        self.markup.push('<');
        self.markup.push_str(name);
        let is_link = ["a", "area"].contains(&name);
        for (attribute, value) in tag.attributes() {
            let is_loaded = LOADED.iter().any(|known| is(attribute, known))
                || !is_link && (is(attribute, "href") || is(attribute, "xlink:href"));
            // Other sizes of a picture have addresses of their own.
            let is_unwanted = is_loaded && is_remote(value) || is(attribute, "srcset");
            if !(self.is_original && is_unwanted) {
                self.attribute(attribute, value);
            }
        }
        self.markup.push('>');
        let order = self.open.len();
        let (_, count) = self.open.entry(name.to_owned()).or_insert((order, 0));
        *count += 1;
    }

    fn close(&mut self, name: &str) {
        // One too many would end the element around this piece.
        if let Some((_, count)) = self.open.get_mut(name)
            && *count > 0
        {
            *count -= 1;
            self.markup.push_str("</");
            self.markup.push_str(name);
            self.markup.push('>');
        }
    }

    /// The colours of the whole page become those of its place.
    fn body(&mut self, tag: &Tag<'_>) {
        if std::mem::replace(&mut self.has_body, true) {
            return;
        }
        let mut style = String::new();
        for (attribute, property) in [("bgcolor", "background-color"), ("text", "color")] {
            let value = tag.attribute(attribute).unwrap_or_default();
            let value = value.trim();
            let is_colour = |sign: char| sign.is_ascii_alphanumeric() || sign == '#';
            if !value.is_empty() && value.chars().all(is_colour) {
                style.push_str(&format!("{property}:{value};"));
            }
        }
        let own = tag.attributes().find(|(name, _)| is(name, "style"));
        style.push_str(own.map_or("", |(_, value)| value));
        self.markup.push_str("<div");
        for (name, value) in tag.attributes() {
            if OF_THE_BODY.iter().any(|known| is(name, known)) {
                self.attribute(name, value);
            }
        }
        if !style.is_empty() {
            self.attribute("style", &style);
        }
        self.markup.push('>');
        let order = self.open.len();
        let (_, count) = self.open.entry("div".to_owned()).or_insert((order, 0));
        *count += 1;
    }

    /// `value` as it stood in the page, with its references.
    fn attribute(&mut self, name: &str, value: &str) {
        let runs_programs = name
            .get(..2)
            .is_some_and(|start| start.eq_ignore_ascii_case("on"));
        if runs_programs || !is_name(name) {
            return;
        }
        if self.is_original && is(name, "style") {
            let style = harmless(&resolve(value, true)).replace('&', "&amp;");
            write_attribute(&mut self.markup, name, &style);
        } else {
            write_attribute(&mut self.markup, name, value);
        }
    }

    fn finish(mut self) -> Fragment {
        let mut open: Vec<(usize, usize, String)> = self
            .open
            .into_iter()
            .filter(|(name, _)| !UNCLOSED.contains(&name.as_str()))
            .map(|(name, (order, count))| (order, count, name))
            .collect();
        open.sort_unstable_by(|one, other| other.cmp(one));
        for (_, count, name) in open {
            for _ in 0..count {
                self.markup.push_str("</");
                self.markup.push_str(&name);
                self.markup.push('>');
            }
        }
        Fragment {
            styles: self.styles,
            markup: self.markup,
        }
    }
}

fn write_attribute(page: &mut String, name: &str, value: &str) {
    page.push(' ');
    page.push_str(name);
    if !value.is_empty() {
        page.push_str("=\"");
        page.push_str(&value.replace('"', "&quot;"));
        page.push('"');
    }
}

fn is(name: &str, known: &str) -> bool {
    name.eq_ignore_ascii_case(known)
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_:.".contains(&byte))
}

/// One line of text as markup. Spaces that form columns or a margin stay.
fn line(text: &str) -> String {
    let mut markup = String::with_capacity(text.len());
    let mut was_space = true;
    for sign in text.chars() {
        let is_space = sign == ' ';
        match sign {
            '<' => markup.push_str("&lt;"),
            '>' => markup.push_str("&gt;"),
            '&' => markup.push_str("&amp;"),
            '"' => markup.push_str("&quot;"),
            '\t' => markup.push_str(TAB),
            ' ' if was_space => markup.push_str("&nbsp;"),
            _ => markup.push(sign),
        }
        was_space = is_space && !was_space;
    }
    markup
}
