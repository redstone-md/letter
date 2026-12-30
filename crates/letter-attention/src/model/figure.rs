use letter_core::SourceRange;
use serde::{Deserialize, Serialize};

/// A number in a mail and a digest of the words beside it, so that "Stored:
/// 212.4 GB" and "Stored: 0.1 GB" are two values of one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figure {
    pub place: u32,
    /// In thousandths.
    pub value: i64,
}

/// A figure and the words it stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundFigure {
    pub figure: Figure,
    pub source: SourceRange,
}
