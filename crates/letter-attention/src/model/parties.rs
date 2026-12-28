use serde::{Deserialize, Serialize};

use super::deadline::AnswerWay;

/// The registrable domain under which an organisation was first seen, such as
/// `host.example`. Joined domains lead to the same id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrganisationId(String);

impl OrganisationId {
    /// Takes a registrable domain; `SenderRules` computes it.
    pub fn new(domain: &str) -> Self {
        Self(domain.trim().trim_end_matches('.').to_lowercase())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Who writes: at a public mail provider the address counts, elsewhere the
/// organisation behind the domain.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Party {
    Organisation(OrganisationId),
    /// A lowercase address.
    Person(String),
}

/// What is known about an organisation, from its mail and from the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organisation {
    pub id: OrganisationId,
    pub name: String,
    /// Joined registrable domains, the first one included.
    pub domains: Vec<String>,
    /// Marked by the user, or proposed at the first start and not refused.
    pub is_important: bool,
    /// Its losses may alert inside the quiet hours.
    pub may_wake: bool,
    /// At least one of its mails was about servers, domains or network.
    pub sends_infrastructure: bool,
    /// Saved by the user. Letter never fills it from a mail.
    pub panel: Option<String>,
    pub answer_way: AnswerWay,
}

/// A server, address or domain that belongs to the user.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OwnObject {
    pub kind: ObjectKind,
    /// As it is shown: `web-1`, `192.0.2.14`, `example.org`.
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    Address,
    Host,
    Domain,
}
