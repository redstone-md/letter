use std::net::IpAddr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A header that servers add on the way.
///
/// The order is the evidence: servers write at the top, so a result counts
/// only above the first `Received` line of a server that is not the user's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceLine {
    Received(Hop),
    /// `Authentication-Results`, unfolded, without the name of the header.
    Results(String),
    /// `Received-SPF`, unfolded.
    Spf(String),
    /// `DKIM-Signature`, unfolded.
    Dkim(String),
}

/// One `Received` line.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hop {
    /// The server that wrote the line, lowercase.
    pub by: Option<String>,
    /// The name the other side gave itself, lowercase.
    pub from: Option<String>,
    /// The address the other side connected from, as `by` saw it.
    pub address: Option<IpAddr>,
    pub at: Option<DateTime<Utc>>,
}

/// What the check on this computer found out about one DKIM signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureCheck {
    /// The domain that signed, lowercase.
    pub domain: String,
    pub verdict: SignatureVerdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureVerdict {
    Valid,
    Invalid,
    /// The key could not be fetched. This is never "failed".
    Unknown,
}
