//! Every version of the text that a mail program may show.

use letter_core::{Alternative, AlternativeKind, Gap, Section};
use mail_parser::{MessagePart, MessageRef, PartFlags, text_to_html};

use super::{
    charset::{decode, text_of},
    html::VisiblePage,
    links,
    reading::{MAX_TEXT, Reading},
    tidy::tidy,
};
use crate::domain::{
    message::ReadStage,
    reply_text::{Stance, sections},
};

/// Parts of one message that are examined.
const MAX_PARTS: usize = 200;

pub(super) struct Displayed {
    pub alternatives: Vec<Alternative>,
    /// The first version without the limit of the rules.
    pub body: String,
}

impl Displayed {
    pub fn read(
        message: MessageRef<'_>,
        stance: Stance,
        stage: ReadStage,
        reading: &mut Reading,
    ) -> Self {
        let plain = reading.take(message.text_body().filter(is_text), MAX_PARTS);
        let designed = reading.take(message.html_body().filter(is_text), MAX_PARTS);
        let mut versions = Vec::new();
        if plain.iter().any(|part| !is_page(part)) {
            versions.push(Version::read(AlternativeKind::Plain, &plain));
        }
        if designed.iter().any(is_page) {
            versions.push(Version::read(AlternativeKind::Html, &designed));
        }
        versions.retain(|version| !version.is_empty());
        let broken = reading.take(message.parts().filter(is_broken), MAX_PARTS);
        if !broken.is_empty() {
            if !versions
                .first()
                .is_some_and(|version| version.kind == AlternativeKind::Plain)
            {
                versions.insert(0, Version::new(AlternativeKind::Plain));
            }
            versions[0].rescue(&broken);
        }

        let mut body = String::new();
        let mut alternatives = Vec::with_capacity(versions.len());
        for version in versions {
            if body.is_empty() {
                body.clone_from(&version.text);
            }
            alternatives.push(version.finish(stance, stage, reading));
        }
        Self { alternatives, body }
    }

    pub fn has_text(&self) -> bool {
        self.alternatives.iter().any(|part| !part.text.is_empty())
    }
}

/// The designed version as it is painted. Plain parts between HTML parts are
/// part of what is shown, so they are converted.
pub(super) fn markup_of(message: MessageRef<'_>) -> Option<String> {
    let parts: Vec<_> = message.html_body().filter(is_text).collect();
    if !parts.iter().any(is_page) {
        return None;
    }
    let markup = parts
        .iter()
        .map(|part| {
            let text = text_of(part).text;
            if is_page(part) {
                text
            } else {
                text_to_html(&text)
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    (!markup.trim().is_empty()).then_some(markup)
}

fn is_text(part: &MessagePart<'_>) -> bool {
    part.is_text()
}

fn is_page(part: &MessagePart<'_>) -> bool {
    part.is_content_type("text", "html")
}

/// A multipart in which no part was found, because its boundary is missing or
/// wrong, or because it lies too deep; or text that was taken for headers.
pub(super) fn is_broken(part: &MessagePart<'_>) -> bool {
    let is_multipart = part
        .content_type()
        .is_some_and(|kind| kind.ctype().eq_ignore_ascii_case("multipart"));
    lacks_blank_line(part)
        || is_multipart
            && part.children().next().is_none()
            && !part.raw_body().trim_ascii().is_empty()
}

/// Whether the headers go on to the end and hold a line that is none. That line
/// is the text, after which nothing is left to show.
fn lacks_blank_line(part: &MessagePart<'_>) -> bool {
    part.flags().intersects(PartFlags::NO_BLANK_LINE)
        && part
            .raw_headers()
            .split(|byte| matches!(byte, b'\r' | b'\n'))
            .any(|line| {
                !line.is_empty()
                    && !line.starts_with(b" ")
                    && !line.starts_with(b"\t")
                    && !line.contains(&b':')
            })
}

struct Version {
    kind: AlternativeKind,
    text: String,
    marks: Vec<Section>,
    links: Vec<letter_core::Link>,
    pictures: Vec<String>,
    is_cut: bool,
    is_damaged: bool,
    is_uncertain: bool,
}

impl Version {
    fn new(kind: AlternativeKind) -> Self {
        Self {
            kind,
            text: String::new(),
            marks: Vec::new(),
            links: Vec::new(),
            pictures: Vec::new(),
            is_cut: false,
            is_damaged: false,
            is_uncertain: false,
        }
    }

    fn read(kind: AlternativeKind, parts: &[MessagePart<'_>]) -> Self {
        let mut version = Self::new(kind);
        for part in parts {
            let decoded = text_of(part);
            version.is_damaged |= decoded.is_damaged;
            let page = if is_page(part) {
                VisiblePage::read(&decoded.text)
            } else {
                VisiblePage {
                    text: tidy(&decoded.text),
                    ..VisiblePage::default()
                }
            };
            version.add(page);
        }
        version
    }

    /// Parts whose structure is broken still have bytes. They are shown as they
    /// are and never count as read.
    fn rescue(&mut self, parts: &[MessagePart<'_>]) {
        for part in parts {
            let bytes = if lacks_blank_line(part) {
                part.raw()
            } else {
                part.raw_body()
            };
            self.add(VisiblePage {
                text: tidy(&decode(bytes, None)),
                is_broken: true,
                ..VisiblePage::default()
            });
        }
    }

    fn add(&mut self, page: VisiblePage) {
        if !page.text.is_empty() {
            if !self.text.is_empty() {
                self.text.push_str("\n\n");
            }
            let offset = self.text.len();
            self.marks
                .extend(page.marks.into_iter().map(|mark| Section {
                    start: mark.start + offset,
                    end: mark.end + offset,
                    ..mark
                }));
            self.text.push_str(&page.text);
        }
        self.links.extend(page.links);
        self.pictures.extend(page.pictures);
        self.is_cut |= page.is_cut;
        self.is_damaged |= page.is_broken;
        self.is_uncertain |= page.is_uncertain;
    }

    fn is_empty(&self) -> bool {
        self.text.is_empty() && self.pictures.is_empty()
    }

    fn finish(mut self, stance: Stance, stage: ReadStage, reading: &mut Reading) -> Alternative {
        if self.text.len() > MAX_TEXT {
            let end = self.text.floor_char_boundary(MAX_TEXT);
            // Half a line could say something else than the whole one.
            let end = self.text[..end].rfind('\n').unwrap_or(end);
            self.text.truncate(end);
            self.marks.retain_mut(|mark| {
                mark.end = mark.end.min(end);
                mark.start < mark.end
            });
            self.is_cut = true;
        }
        self.is_cut |= !links::add_written(&self.text, &mut self.links);
        if self.is_cut {
            reading.miss(Gap::TooLarge);
        }
        if self.is_damaged && stage == ReadStage::Complete {
            reading.miss(Gap::Unreadable);
        }
        Alternative {
            kind: self.kind,
            sections: sections(&self.text, &self.marks, stance),
            text: self.text,
            links: self.links,
            pictures: self.pictures,
            is_complete: stage == ReadStage::Complete
                && !self.is_cut
                && !self.is_damaged
                && !self.is_uncertain,
        }
    }
}
