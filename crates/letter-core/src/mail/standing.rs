use serde::{Deserialize, Serialize};

/// Whether the visible sender is the real one. Never shown as danger or as
/// praise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// DKIM or SPF passed and belongs to the visible domain.
    Proven,
    /// There is no usable result. This is not "failed".
    NotConfirmed,
    /// More than one From, results that disagree with it, or a sender who was
    /// proven before and is not now.
    Contradicted,
}

impl Standing {
    const ALL: [Self; 3] = [Self::Proven, Self::NotConfirmed, Self::Contradicted];

    /// The stored word.
    pub fn word(self) -> &'static str {
        match self {
            Self::Proven => "proven",
            Self::NotConfirmed => "not_confirmed",
            Self::Contradicted => "contradicted",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|standing| standing.word() == word)
    }

    /// Whether this sender is known at least as well as `other`.
    pub fn is_as_sure_as(self, other: Self) -> bool {
        let doubt = |standing| match standing {
            Self::Proven => 0,
            Self::NotConfirmed => 1,
            Self::Contradicted => 2,
        };
        doubt(self) <= doubt(other)
    }
}
