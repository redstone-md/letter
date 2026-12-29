use serde::{Deserialize, Serialize};

use super::text::SourceRange;

/// One stored line of an analysis. `mail.db` keeps it without understanding
/// it; `letter-attention` writes and reads the content. Only `TYPE`,
/// `MARK` and `STANDING` have a value that both sides know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRecord {
    /// A short stable word such as `reason` or `deadline`; it can be queried.
    pub kind: String,
    /// JSON, except for `TYPE`, `MARK` and `STANDING`, which hold a plain word.
    pub value: String,
    pub source: Option<SourceRange>,
}

impl FactRecord {
    /// The kind of the line that holds `MailKind::word`.
    pub const TYPE: &'static str = "type";
    /// The kind of a line that holds `ContentMark::word`.
    pub const MARK: &'static str = "mark";
    /// The kind of the line that holds `Standing::word`: `mail.db` asks it
    /// before a message may change a meeting.
    pub const STANDING: &'static str = "standing";
}
