use serde::{Deserialize, Serialize};

/// Where Letter shows a received message. Every one has exactly one place.
///
/// It is local: the server's folders are a different thing and never change
/// because of it.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// An open case.
    NeedsMe,
    /// Letter cannot prove that the message is harmless. Everything that was
    /// not analysed, or failed to be, stands here.
    #[default]
    Unclear,
    /// Put away until a date or an answer.
    Later,
    /// Ordinary mail without a demand. It has no name on screen.
    Ordinary,
    /// A text or a newsletter the user agreed to keep quiet.
    Quiet,
    Spam,
}

impl Place {
    pub const ALL: [Self; 6] = [
        Self::NeedsMe,
        Self::Unclear,
        Self::Later,
        Self::Ordinary,
        Self::Quiet,
        Self::Spam,
    ];

    /// The number databases store.
    pub fn code(self) -> i64 {
        match self {
            Self::NeedsMe => 0,
            Self::Unclear => 1,
            Self::Later => 2,
            Self::Ordinary => 3,
            Self::Quiet => 4,
            Self::Spam => 5,
        }
    }

    /// An unknown number is Unclear, because that place is visible.
    pub fn from_code(code: i64) -> Self {
        Self::ALL
            .into_iter()
            .find(|place| place.code() == code)
            .unwrap_or_default()
    }

    /// Whether a message stays here, with its kept copy, although the server
    /// no longer has it.
    pub fn outlives_server(self) -> bool {
        matches!(self, Self::NeedsMe | Self::Unclear | Self::Later)
    }
}
