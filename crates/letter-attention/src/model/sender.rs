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
