use serde::{Deserialize, Serialize};

/// How an open mail is shown.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ReadingSettings {
    /// Opens every mail as text. The design stays one press away.
    pub always_text: bool,
}
