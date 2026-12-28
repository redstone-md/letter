use serde::{Deserialize, Serialize};

/// Chooses icon and group of a message. It never decides whether a rule counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailKind {
    Person,
    Infrastructure,
    Money,
    Travel,
    Security,
    Social,
    Newsletter,
    Advert,
    #[default]
    Unknown,
}

impl MailKind {
    pub const ALL: [Self; 9] = [
        Self::Person,
        Self::Infrastructure,
        Self::Money,
        Self::Travel,
        Self::Security,
        Self::Social,
        Self::Newsletter,
        Self::Advert,
        Self::Unknown,
    ];

    /// The stored word, which is also what `type:` takes in a search.
    pub fn word(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Infrastructure => "infrastructure",
            Self::Money => "money",
            Self::Travel => "travel",
            Self::Security => "security",
            Self::Social => "social",
            Self::Newsletter => "newsletter",
            Self::Advert => "advert",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }
}
