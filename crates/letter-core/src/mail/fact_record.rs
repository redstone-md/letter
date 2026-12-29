use serde::{Deserialize, Serialize};

use super::text::SourceRange;

/// One stored line of an analysis. `mail.db` keeps it without understanding
/// it; `letter-attention` writes and reads the content. Only the lines that a
/// search asks for, `TYPE` and `MARK`, have a value that both sides know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRecord {
    /// A short stable word such as `reason` or `deadline`; it can be queried.
    pub kind: String,
    /// JSON, except for `TYPE` and `MARK`, which hold a plain word.
    pub value: String,
    pub source: Option<SourceRange>,
}

impl FactRecord {
    /// The kind of the line that holds `MailKind::word`.
    pub const TYPE: &'static str = "type";
    /// The kind of a line that holds `ContentMark::word`.
    pub const MARK: &'static str = "mark";
}
