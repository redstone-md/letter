use letter_core::SourceRange;

/// What a second reader makes of a mail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Above zero it speaks of something the user should know. It grows with
    /// how sure the reader is, and is no probability.
    pub weight: f32,
    /// The sentence that weighed most, to be shown as the reason.
    pub source: SourceRange,
}
