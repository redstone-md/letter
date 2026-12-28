use serde::{Deserialize, Serialize};

use super::text::SourceRange;

/// One stored line of an analysis. `mail.db` keeps it without understanding
/// it; `letter-attention` writes and reads the content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRecord {
    /// A short stable word such as `reason` or `deadline`; it can be queried.
    pub kind: String,
    /// JSON.
    pub value: String,
    pub source: Option<SourceRange>,
}
