use crate::page::Area;

/// What a page says, in reading order, for a screen reader and for tests. Text
/// that the page hides is not in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    pub items: Vec<OutlineItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutlineItem {
    pub kind: OutlineKind,
    /// What is read aloud: the words, or what the sender says about a picture.
    pub text: String,
    /// Where it stands, one area for each line.
    pub areas: Vec<Area>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutlineKind {
    /// From 1 to 6.
    Heading(u8),
    Text,
    ListEntry,
    /// With its address, which `PageEvent::Open` would bring.
    Link(String),
    /// Without the text of the sender it is a picture that nobody can describe.
    Picture,
}
