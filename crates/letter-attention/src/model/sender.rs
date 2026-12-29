pub use letter_core::Standing;
use serde::{Deserialize, Serialize};

/// What a standing rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    /// Results written by the user's own server.
    ServerResults,
    /// The signature was checked on this computer.
    LocalSignature,
    /// The message came straight from a host the user marked as an own one.
    OwnHost,
    /// Nothing usable was found.
    None,
}

/// What earlier mail says about a sender, as of the arrival of this message
/// and over all own mailboxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    New,
    KnownOrganisation,
    /// The user has written to this person.
    KnownPerson {
        times_written: u32,
    },
}

impl Relation {
    pub fn is_known(self) -> bool {
        self != Self::New
    }
}
