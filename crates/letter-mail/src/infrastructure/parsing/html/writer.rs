use letter_core::{Section, SectionKind};

use super::super::{reading::MAX_TEXT, tidy::is_invisible};

/// What stands between two pieces of text; a larger one covers a smaller one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Break {
    #[default]
    None,
    Space,
    Line,
    /// An empty line.
    Paragraph,
}

impl Break {
    /// The break at both ends of an element.
    pub fn before(element: &str) -> Self {
        match element {
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "ul" | "ol" | "dl"
            | "pre" => Self::Paragraph,
            "div" | "table" | "tr" | "li" | "dt" | "dd" | "hr" | "br" | "center" | "address"
            | "article" | "aside" | "section" | "header" | "footer" | "main" | "nav" | "form"
            | "fieldset" | "figure" | "figcaption" | "caption" | "body" | "html" | "thead"
            | "tbody" | "tfoot" | "option" | "details" | "summary" => Self::Line,
            "td" | "th" => Self::Space,
            _ => Self::None,
        }
    }
}

/// Writes text the way it is stored: single spaces, no white space at the ends
/// of lines, at most one empty line in a row.
#[derive(Debug, Default)]
pub(super) struct Writer {
    pub text: String,
    pub marks: Vec<Section>,
    /// There was more text than is examined.
    pub is_full: bool,
    waiting: Break,
}

impl Writer {
    pub fn pause(&mut self, at_least: Break) {
        self.waiting = self.waiting.max(at_least);
    }

    /// Two line breaks in a row leave an empty line.
    pub fn end_line(&mut self) {
        self.waiting = if self.waiting < Break::Line {
            Break::Line
        } else {
            Break::Paragraph
        };
    }

    pub fn write(&mut self, text: &str, keeps_lines: bool) {
        for sign in text.chars() {
            if keeps_lines && sign == '\n' {
                self.end_line();
            } else if sign.is_whitespace() {
                self.pause(Break::Space);
            } else if !is_invisible(sign) && !(sign == '\u{200c}' && self.waiting != Break::None) {
                self.push(sign);
            }
            if self.is_full {
                return;
            }
        }
    }

    fn push(&mut self, sign: char) {
        if self.text.len() >= MAX_TEXT {
            self.is_full = true;
            return;
        }
        let waiting = std::mem::take(&mut self.waiting);
        if !self.text.is_empty() {
            self.text.push_str(match waiting {
                Break::None => "",
                Break::Space => " ",
                Break::Line => "\n",
                Break::Paragraph => "\n\n",
            });
        }
        self.text.push(sign);
    }

    /// Marks everything written since `start`, unless a mark around it says
    /// more.
    pub fn mark(&mut self, kind: SectionKind, start: usize) {
        let end = self.text.len();
        if start < end {
            self.marks.push(Section { kind, start, end });
        }
    }
}
