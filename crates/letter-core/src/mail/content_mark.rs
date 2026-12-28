use serde::{Deserialize, Serialize};

/// Something in a text that people search for or that must not get out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentMark {
    /// A one-time code to sign in or to confirm something.
    Code,
    /// A sign-in or a new password, also in mail of another `MailKind`: who has
    /// the link in it can take over an account.
    SignIn,
    /// An amount of money.
    Amount,
}

impl ContentMark {
    pub const ALL: [Self; 3] = [Self::Code, Self::SignIn, Self::Amount];

    /// The stored word, which is also what `has:` takes in a search.
    pub fn word(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::SignIn => "sign_in",
            Self::Amount => "amount",
        }
    }
}
