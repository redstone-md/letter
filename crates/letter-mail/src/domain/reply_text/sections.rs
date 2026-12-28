use letter_core::{Section, SectionKind};

use super::markers::{self, Fence, Label, Title};

/// Programs wrap a long "On … wrote:" line over at most this many lines.
const MAX_ATTRIBUTION_LINES: usize = 3;
/// Blank lines that may stand between it and the quote.
const MAX_GAP: usize = 2;
/// Lines after "From:" in which the rest of a copied head must stand.
const HEAD_LINES: usize = 8;
const HEAD_LABELS: usize = 2;
/// A longer text below "--" is no signature: a demand must not hide in it.
const MAX_SIGNATURE_LINES: usize = 12;
const MAX_SIGNATURE_BYTES: usize = 1000;
/// With less text of its own, a message is its evidence.
const MIN_OWN_TEXT: usize = 40;

/// Finds what is new in a text and what was quoted, forwarded or pasted. The
/// result is in order and without gaps; it is empty when everything is new.
///
/// `known` holds what the markup already said, in order and not overlapping.
/// Doubtful lines count as new, because new text weighs more.
pub(crate) fn sections(text: &str, known: &[Section], is_forward: bool) -> Vec<Section> {
    let mut outline = Outline::read(text, known);
    outline.find_evidence();
    outline.find_forwarded(is_forward);
    outline.find_quotes();
    outline.find_signature();
    outline.settle();
    outline.into_sections(text.len())
}

struct Line<'t> {
    start: usize,
    /// Without white space around it.
    text: &'t str,
    kind: SectionKind,
}

struct Outline<'t> {
    lines: Vec<Line<'t>>,
}

impl<'t> Outline<'t> {
    fn read(text: &'t str, known: &[Section]) -> Self {
        let mut known = known.iter().peekable();
        let mut start = 0;
        let lines = text
            .split_inclusive('\n')
            .map(|line| {
                let here = start;
                start += line.len();
                while known.next_if(|mark| mark.end <= here).is_some() {}
                Line {
                    start: here,
                    text: line.trim(),
                    kind: known
                        .peek()
                        .filter(|mark| mark.start <= here)
                        .map_or(SectionKind::Newest, |mark| mark.kind),
                }
            })
            .collect();
        Self { lines }
    }

    fn is_new(&self, index: usize) -> bool {
        self.lines[index].kind == SectionKind::Newest
    }

    fn mark(&mut self, range: impl Iterator<Item = usize>, kind: SectionKind) {
        for index in range {
            self.lines[index].kind = kind;
        }
    }

    /// Without its end line a fence says nothing.
    fn find_evidence(&mut self) {
        let mut start = None;
        for index in 0..self.lines.len() {
            match markers::fence(self.lines[index].text) {
                Some(Fence::Start) if self.is_new(index) => start = start.or(Some(index)),
                Some(Fence::End) => {
                    if let Some(start) = start.take() {
                        self.mark(start..=index, SectionKind::Evidence);
                    }
                }
                _ => {}
            }
        }
    }

    fn find_forwarded(&mut self, is_forward: bool) {
        let mut previous = SectionKind::Newest;
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            if line.text.is_empty() {
                continue;
            }
            let opens_quote = line.kind == SectionKind::Quoted && previous != SectionKind::Quoted;
            previous = line.kind;
            if !opens_quote && !self.is_new(index) {
                continue;
            }
            let kind = match markers::title(line.text) {
                Some(Title::Forward) => SectionKind::Forwarded,
                None if !self.is_copied_head(index) => continue,
                _ if is_forward => SectionKind::Forwarded,
                _ => SectionKind::Quoted,
            };
            if opens_quote {
                let end = (index..self.lines.len())
                    .find(|line| self.lines[*line].kind != SectionKind::Quoted)
                    .unwrap_or(self.lines.len());
                self.mark(index..end, kind);
                continue;
            }
            let has_rule = index > 0 && markers::is_rule(self.lines[index - 1].text);
            self.mark(index - usize::from(has_rule)..self.lines.len(), kind);
            return;
        }
    }

    /// "From: … Sent: … To: … Subject: …", as Outlook writes it.
    fn is_copied_head(&self, index: usize) -> bool {
        markers::label(self.lines[index].text) == Some(Label::From)
            && self.lines[index + 1..]
                .iter()
                .filter(|line| !line.text.is_empty())
                .take(HEAD_LINES)
                .filter(|line| markers::label(line.text) == Some(Label::Other))
                .count()
                >= HEAD_LABELS
    }

    fn find_quotes(&mut self) {
        for index in 0..self.lines.len() {
            if self.is_new(index) && self.lines[index].text.starts_with('>') {
                self.lines[index].kind = SectionKind::Quoted;
            }
        }
        for index in 1..self.lines.len() {
            let kind = self.lines[index].kind;
            let is_block = matches!(kind, SectionKind::Quoted | SectionKind::Evidence);
            if !is_block || self.lines[index - 1].kind == kind {
                continue;
            }
            let Some(first) = self.attribution_above(index) else {
                continue;
            };
            let end = (index..self.lines.len())
                .find(|line| self.lines[*line].kind != kind)
                .unwrap_or(self.lines.len());
            self.mark(first..end, SectionKind::Quoted);
        }
    }

    /// The first line of the "On … wrote:" above a block.
    fn attribution_above(&self, block: usize) -> Option<usize> {
        let end = (0..block)
            .rev()
            .take(MAX_GAP + 1)
            .find(|index| !self.lines[*index].text.is_empty())?;
        if !self.is_new(end) || !markers::ends_attribution(self.lines[end].text) {
            return None;
        }
        // The date begins it, so the lines above belong to it only up to one.
        let first = (0..=end)
            .rev()
            .take(MAX_ATTRIBUTION_LINES)
            .take_while(|index| self.is_new(*index) && !self.lines[*index].text.is_empty())
            .find(|index| markers::has_date(self.lines[*index].text));
        Some(first.unwrap_or(end))
    }

    fn find_signature(&mut self) {
        for index in 0..self.lines.len() {
            if !self.is_new(index) {
                continue;
            }
            match self.lines[index].text {
                "--" => {
                    let run = || (index..self.lines.len()).take_while(|line| self.is_new(*line));
                    let lines = run().filter(|line| !self.lines[*line].text.is_empty());
                    let (mut count, mut bytes) = (0, 0);
                    for line in lines.take(MAX_SIGNATURE_LINES + 1) {
                        count += 1;
                        bytes += self.lines[line].text.len();
                    }
                    if count <= MAX_SIGNATURE_LINES && bytes <= MAX_SIGNATURE_BYTES {
                        let end = run().last().unwrap_or(index);
                        self.mark(index..=end, SectionKind::Signature);
                    }
                }
                "-----BEGIN PGP SIGNATURE-----" => {
                    let end = (index..self.lines.len())
                        .find(|line| self.lines[*line].text == "-----END PGP SIGNATURE-----");
                    let Some(end) = end else { return };
                    self.mark(index..=end, SectionKind::Signature);
                }
                _ => {}
            }
        }
    }

    /// A message that is hardly more than its evidence is read as new.
    fn settle(&mut self) {
        let own: usize = self
            .lines
            .iter()
            .filter(|line| line.kind == SectionKind::Newest)
            .map(|line| line.text.chars().count())
            .sum();
        if own < MIN_OWN_TEXT {
            for line in &mut self.lines {
                if line.kind == SectionKind::Evidence {
                    line.kind = SectionKind::Newest;
                }
            }
        }
    }

    fn into_sections(self, length: usize) -> Vec<Section> {
        let mut sections: Vec<Section> = Vec::new();
        for line in self.lines.iter().filter(|line| !line.text.is_empty()) {
            if sections.last().is_some_and(|last| last.kind == line.kind) {
                continue;
            }
            let start = if sections.is_empty() { 0 } else { line.start };
            if let Some(last) = sections.last_mut() {
                last.end = start;
            }
            sections.push(Section {
                kind: line.kind,
                start,
                end: length,
            });
        }
        let has = |kind| sections.iter().any(|section| section.kind == kind);
        let is_plain = sections.len() < 2 && has(SectionKind::Newest);
        // Only a quote or a signature: somebody sent it on purpose.
        let has_content = has(SectionKind::Newest) || has(SectionKind::Forwarded);
        if is_plain || !has_content {
            return Vec::new();
        }
        sections
    }
}
