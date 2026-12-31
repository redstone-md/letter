use serde::{Deserialize, Serialize};

/// How an open mail is shown.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ReadingSettings {
    /// Opens every mail as text. The design stays one press away.
    pub always_text: bool,
    /// The language that mail is translated into, as a code. `None` is the
    /// one of the interface.
    pub translate_to: Option<String>,
    /// Languages that the user reads. Empty means those of the interface and
    /// the system.
    pub reads: Vec<String>,
    /// Languages whose mail no translation is offered for.
    pub never_offer: Vec<String>,
}
