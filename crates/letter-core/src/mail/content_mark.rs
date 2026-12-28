use serde::{Deserialize, Serialize};

/// Something in a text that people search for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentMark {
    /// A one-time code to sign in or to confirm something.
    Code,
    /// An amount of money.
    Amount,
}

impl ContentMark {
    /// The stored word, which is also what `has:` takes in a search.
    pub fn word(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Amount => "amount",
        }
    }
}
