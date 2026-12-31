use std::ops::Range;

use super::catalogue::LanguagePair;

/// Some paragraphs to translate, in the order in which they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub pair: LanguagePair,
    pub paragraphs: Vec<Paragraph>,
}

/// A text without line breaks that mean something.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Paragraph {
    pub text: String,
    /// The bytes of the words of each link, in order and apart from each other.
    pub links: Vec<Range<usize>>,
}

/// The text of a mail never reaches a log.
impl std::fmt::Debug for Paragraph {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Paragraph")
            .field("length", &self.text.len())
            .field("links", &self.links.len())
            .finish()
    }
}

/// A paragraph in the other language.
#[derive(Clone, PartialEq, Eq)]
pub struct Translated {
    /// Its place in the order.
    pub index: usize,
    pub text: String,
    /// Where the words of each link stand now. `None` when they were not
    /// found; whoever shows the text must not drop the link then.
    pub links: Vec<Option<Range<usize>>>,
    /// Sentences left as written, because their translation was not safe.
    pub kept: usize,
}

impl std::fmt::Debug for Translated {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Translated")
            .field("index", &self.index)
            .field("length", &self.text.len())
            .field("kept", &self.kept)
            .finish()
    }
}
