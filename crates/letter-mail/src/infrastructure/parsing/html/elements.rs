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
const UNSEEN_ELEMENTS: &[&str] = &["template", "datalist"];
/// Their content is crossed out.
const STRUCK_ELEMENTS: &[&str] = &["s", "del", "strike"];

const QUOTES: &[&str] = &[
    "gmail_quote",
    "gmail_quote_container",
    "yahoo_quoted",
    "moz-cite-prefix",
    "protonmail_quote",
    "tutanota_quote",
    "mail-editor-reference-message-container",
];
/// Outlook marks only the head of the earlier message; its text follows.
const QUOTES_TO_THE_END: &[&str] = &["divrplyfwdmsg"];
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
    is_unseen: bool,
    /// A quote by its markup, also inside another one.
    is_quote: bool,
    keeps_lines: bool,
    /// Its words are crossed out, by itself or by an element around it.
    is_struck: bool,
    /// Where the words begin that this element crosses out.
    strikes_from: Option<usize>,
    /// Its section ends with the page.
    goes_on: bool,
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
    /// Where a quote begins that goes on to the end of the page.
    last_quote: Option<usize>,
}

impl Elements {
    pub fn are_visible(&self) -> bool {
        self.open
            .last()
            .is_none_or(|last| !last.is_gone && !last.is_sizeless && !last.is_unseen)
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
        let is_unseen = look
            .is_unseen
            .unwrap_or(parent.is_some_and(|parent| parent.is_unseen));
        let keeps_lines = tag.name == "pre"
            || look.keeps_lines
            || parent.is_some_and(|parent| parent.keeps_lines);
        let was_struck = parent.is_some_and(|parent| parent.is_struck);
        let is_struck = was_struck
            || look.is_struck
            || STRUCK_ELEMENTS.contains(&tag.name.as_str())
            || sheet.strikes(tag);
        if VOID_ELEMENTS.contains(&tag.name.as_str()) {
            return !is_gone && !is_unseen;
        }
        let kind = kind_of(tag, look);
        let mark = kind.filter(|_| !self.has_mark);
        if mark.is_some() {
            self.has_mark = true;
            writer.pause(Break::Line);
        }
        *self.counts.entry(tag.name.clone()).or_default() += 1;
        let is_read = !is_gone && !is_sizeless && !is_unseen;
        let strikes_from = (is_struck && !was_struck && is_read).then(|| writer.strike());
        self.open.push(Element {
            name: tag.name.clone(),
            is_gone,
            is_sizeless,
            is_unseen,
            is_quote: tag.name == "blockquote" && kind == Some(SectionKind::Quoted),
            keeps_lines,
            is_struck,
            strikes_from,
            goes_on: mark.is_some() && calls_itself(tag, QUOTES_TO_THE_END),
            mark: mark.map(|kind| (kind, writer.text.len())),
        });
        // Pictures have a size of their own.
        !is_gone && !is_unseen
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
        if let Some(start) = self.last_quote.take() {
            writer.mark(SectionKind::Quoted, start);
        }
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
        if let Some(start) = element.strikes_from {
            writer.end_strike(start);
        }
        if element.goes_on {
            self.last_quote = element.mark.map(|(_, start)| start);
            writer.pause(Break::Line);
            return Some(element.name);
        }
        // Gmail puts an answer between two quotes into the frame of both.
        let ended = element.mark.or_else(|| {
            let frame = self.open.last_mut().filter(|_| element.is_quote)?;
            let is_open = !frame.is_quote && !frame.goes_on;
            frame
                .mark
                .take_if(|(kind, _)| is_open && *kind == SectionKind::Quoted)
        });
        if let Some((kind, start)) = ended {
            self.has_mark = false;
            writer.mark(kind, start);
            writer.pause(Break::Line);
        }
        Some(element.name)
    }
}

fn calls_itself(tag: &Tag<'_>, names: &[&str]) -> bool {
    let is_one = |name: &str| names.iter().any(|known| known.eq_ignore_ascii_case(name));
    let classes = tag.attribute("class").unwrap_or_default();
    let id = tag.attribute("id").unwrap_or_default();
    classes.split_whitespace().chain([&*id]).any(is_one)
}

/// The section that an element forms by what it calls itself.
fn kind_of(tag: &Tag<'_>, look: Look) -> Option<SectionKind> {
    if calls_itself(tag, FORWARDS) {
        return Some(SectionKind::Forwarded);
    }
    if calls_itself(tag, QUOTES) || calls_itself(tag, QUOTES_TO_THE_END) {
        return Some(SectionKind::Quoted);
    }
    if calls_itself(tag, SIGNATURES) {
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
