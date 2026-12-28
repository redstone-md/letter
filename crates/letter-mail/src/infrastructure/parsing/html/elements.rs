use std::collections::HashMap;

use letter_core::SectionKind;

use super::{
    lexer::Tag,
    style::{Look, Sheet},
    writer::{Break, Writer},
};

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
/// Their content is not shown by mail programs.
const UNSEEN_ELEMENTS: &[&str] = &["template", "svg", "select", "datalist"];

const QUOTES: &[&str] = &[
    "gmail_quote",
    "gmail_quote_container",
    "yahoo_quoted",
    "moz-cite-prefix",
    "protonmail_quote",
    "tutanota_quote",
    "divrplyfwdmsg",
    "mail-editor-reference-message-container",
];
const FORWARDS: &[&str] = &["moz-forward-container"];
const SIGNATURES: &[&str] = &[
    "gmail_signature",
    "moz-signature",
    "protonmail_signature_block",
    "signature",
    "x_signature",
];

/// How far up an element looks for one that it ends without a closing tag.
const REACH: usize = 64;

struct Element {
    name: String,
    is_gone: bool,
    is_sizeless: bool,
    keeps_lines: bool,
    /// The section that this element forms, and where it begins.
    mark: Option<(SectionKind, usize)>,
}

/// The open elements, outermost first.
#[derive(Default)]
pub(super) struct Elements {
    open: Vec<Element>,
    /// Tells without a search whether a closing tag has a partner.
    counts: HashMap<String, usize>,
    /// An open element is marked, so nothing inside is marked again.
    has_mark: bool,
}

impl Elements {
    pub fn are_visible(&self) -> bool {
        self.open
            .last()
            .is_none_or(|last| !last.is_gone && !last.is_sizeless)
    }

    pub fn keeps_lines(&self) -> bool {
        self.open.last().is_some_and(|last| last.keeps_lines)
    }

    /// Returns whether the element itself can be seen.
    pub fn open(&mut self, tag: &Tag<'_>, sheet: &Sheet, writer: &mut Writer) -> bool {
        if tag.name == "br" {
            writer.end_line();
        }
        let look = tag
            .attribute("style")
            .map_or_else(Look::default, |style| Look::read(&style));
        let parent = self.open.last();
        let is_gone = parent.is_some_and(|parent| parent.is_gone)
            || look.is_gone
            || tag.attribute("hidden").is_some()
            || UNSEEN_ELEMENTS.contains(&tag.name.as_str())
            || (!look.is_shown && sheet.hides(tag));
        let is_sizeless = look
            .is_sizeless
            .unwrap_or(parent.is_some_and(|parent| parent.is_sizeless));
        let keeps_lines = tag.name == "pre"
            || look.keeps_lines
            || parent.is_some_and(|parent| parent.keeps_lines);
        if VOID_ELEMENTS.contains(&tag.name.as_str()) {
            return !is_gone;
        }
        let mark = if self.has_mark {
            None
        } else {
            kind_of(tag, look)
        };
        if mark.is_some() {
            self.has_mark = true;
            writer.pause(Break::Line);
        }
        *self.counts.entry(tag.name.clone()).or_default() += 1;
        self.open.push(Element {
            name: tag.name.clone(),
            is_gone,
            is_sizeless,
            keeps_lines,
            mark: mark.map(|kind| (kind, writer.text.len())),
        });
        // Pictures have a size of their own.
        !is_gone
    }

    /// Closes the innermost element of this name with everything inside.
    pub fn close(&mut self, name: &str, writer: &mut Writer) {
        if self.counts.get(name).is_none_or(|count| *count == 0) {
            return;
        }
        while self.pop(writer).is_some_and(|closed| closed != name) {}
    }

    pub fn close_all(&mut self, writer: &mut Writer) {
        while self.pop(writer).is_some() {}
    }

    /// `<p>`, `<li>`, `<td>` and `<tr>` often have no closing tag. A hidden one
    /// must not hide what follows it.
    pub fn close_implied(&mut self, next: &str, writer: &mut Writer) {
        let (ended, limits): (&[&str], &[&str]) = match next {
            "li" => (&["li"], &["ul", "ol"]),
            "td" | "th" => (&["td", "th"], &["table"]),
            "tr" | "tbody" | "tfoot" => (&["tr"], &["table"]),
            _ if Break::before(next) >= Break::Line && next != "br" => {
                (&["p"], &["table", "td", "th", "button"])
            }
            _ => return,
        };
        let found = self
            .open
            .iter()
            .rev()
            .take(REACH)
            .take_while(|element| !limits.contains(&element.name.as_str()))
            .position(|element| ended.contains(&element.name.as_str()));
        for _ in 0..found.map_or(0, |above| above + 1) {
            self.pop(writer);
        }
    }

    fn pop(&mut self, writer: &mut Writer) -> Option<String> {
        let element = self.open.pop()?;
        if let Some(count) = self.counts.get_mut(&element.name) {
            *count -= 1;
        }
        if let Some((kind, start)) = element.mark {
            self.has_mark = false;
            writer.mark(kind, start);
            writer.pause(Break::Line);
        }
        Some(element.name)
    }
}

/// The section that an element forms by what it calls itself.
fn kind_of(tag: &Tag<'_>, look: Look) -> Option<SectionKind> {
    let classes = tag.attribute("class").unwrap_or_default().to_lowercase();
    let id = tag.attribute("id").unwrap_or_default().to_lowercase();
    let is_one_of = |names: &[&str]| {
        classes
            .split_whitespace()
            .chain([id.as_str()])
            .any(|name| names.contains(&name))
    };
    if is_one_of(FORWARDS) {
        return Some(SectionKind::Forwarded);
    }
    if is_one_of(QUOTES) {
        return Some(SectionKind::Quoted);
    }
    if is_one_of(SIGNATURES) {
        return Some(SectionKind::Signature);
    }
    if tag.name != "blockquote" {
        return None;
    }
    let is_quote = look.has_left_line
        || tag
            .attribute("type")
            .is_some_and(|kind| kind.eq_ignore_ascii_case("cite"));
    // Without a sign of a reply, somebody pasted the text there.
    Some(if is_quote {
        SectionKind::Quoted
    } else {
        SectionKind::Evidence
    })
}
