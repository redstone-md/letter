use serde::{Deserialize, Serialize};

/// One displayed version of a message. Rules read every one of them, because a
/// reader sees only the one the mail program picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alternative {
    pub kind: AlternativeKind,
    /// What a reader sees, without markup. Several parts of one kind that are
    /// shown together follow one another, divided by a blank line.
    pub text: String,
    /// Where new text, quotes and forwarded blocks stand, in order and without
    /// gaps. Empty when everything is new.
    pub sections: Vec<Section>,
    pub links: Vec<Link>,
    /// Addresses of the pictures, one entry for each time one is shown.
    pub pictures: Vec<String>,
    /// False when any of the text is missing.
    pub is_complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlternativeKind {
    Plain,
    Html,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub target: String,
    /// The words the link stands on.
    pub label: String,
}

/// Bytes `start..end` of `Alternative::text`, on character boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub kind: SectionKind,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKind {
    /// What the sender wrote now.
    #[default]
    Newest,
    Signature,
    Quoted,
    Forwarded,
    /// The complaint or log that a provider pasted into its own text.
    Evidence,
}

/// The words a value was read from. A value without one is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceRange {
    pub part: TextPart,
    /// Bytes into the text of `part`, on character boundaries.
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPart {
    /// `MessageContent::subject`.
    Subject,
    /// `Alternative::text` of the alternative of that kind.
    Plain,
    Html,
}

impl From<AlternativeKind> for TextPart {
    fn from(kind: AlternativeKind) -> Self {
        match kind {
            AlternativeKind::Plain => Self::Plain,
            AlternativeKind::Html => Self::Html,
        }
    }
}

impl Alternative {
    /// A complete text in which everything is new.
    pub fn whole(kind: AlternativeKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            sections: Vec::new(),
            links: Vec::new(),
            pictures: Vec::new(),
            is_complete: true,
        }
    }

    /// The pieces of one kind of section. Ranges that do not fit the text are
    /// left out, so a damaged record cannot cause a panic.
    pub fn pieces(&self, kind: SectionKind) -> impl Iterator<Item = (usize, &str)> {
        let everything = self.sections.is_empty() && kind == SectionKind::Newest;
        let whole = everything.then_some((0, self.text.as_str()));
        let parts = self
            .sections
            .iter()
            .filter(move |section| section.kind == kind)
            .filter_map(|section| {
                let text = self.text.get(section.start..section.end)?;
                Some((section.start, text))
            });
        whole.into_iter().chain(parts)
    }
}
