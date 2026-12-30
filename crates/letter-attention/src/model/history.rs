use std::net::IpAddr;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::MessageKey;

use super::{figure::Figure, parties::Party, text::TextPrint};

/// What one message teaches the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub key: MessageKey,
    pub at: DateTime<Utc>,
    pub party: Party,
    /// The visible address, lowercase. For mail of the user: whom it went to
    /// stands in `written_to` and this is the user's own.
    pub address: String,
    pub is_proven: bool,
    /// The address of the last hop, as the user's server saw it.
    pub hop: Option<IpAddr>,
    /// Proven mail about servers, domains or network. Three such mails, or one
    /// that names an own object, make the organisation one whose texts are
    /// watched; see `Observation::MARKING`.
    pub is_infrastructure: bool,
    /// It names a server, address or domain of the user.
    pub names_mine: bool,
    pub prints: Vec<TextPrint>,
    /// Only of proven mail, so that nobody else can teach what is usual.
    pub figures: Vec<Figure>,
    /// Lowercase addresses the user wrote to; empty for received mail.
    pub written_to: Vec<String>,
}

impl Observation {
    /// So many infrastructure mails of an organisation mark it. One alone may
    /// be a sign-in notice in unusual words.
    pub const MARKING: u32 = 3;
}

/// The result of recording a message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recorded {
    /// False when this message was recorded before.
    pub is_new: bool,
    /// Messages that arrived later and whose facts may change, because this
    /// one was read after them. The program places them again.
    pub affected: Vec<MessageKey>,
}

/// Mail of a party that arrived before a given moment, in all mailboxes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SenderHistory {
    pub count: u32,
    pub proven: u32,
    pub first_seen: Option<DateTime<Utc>>,
    pub last_seen: Option<DateTime<Utc>>,
    /// Of proven mail alone; a relation needs 14 days.
    pub first_proven: Option<DateTime<Utc>>,
    pub last_proven: Option<DateTime<Utc>>,
    /// Times the user wrote to the address, or to anyone at the organisation.
    pub written_to: u32,
    /// Networks of the last hop (/24 or /48) with the number of mails and the
    /// first and last date.
    pub networks: Vec<(IpAddr, u32, DateTime<Utc>, DateTime<Utc>)>,
}

impl SenderHistory {
    /// Fewer mails, or mails of fewer days, can be prepared by a stranger.
    pub const ENOUGH_MAILS: u32 = 3;
    /// The time between the first and the last of them.
    pub const ENOUGH_TIME: TimeDelta = TimeDelta::days(14);

    /// The /24 or /48 an address belongs to, as `networks` names it.
    pub fn network(address: IpAddr) -> IpAddr {
        match address.to_canonical() {
            IpAddr::V4(address) => {
                let [one, two, three, _] = address.octets();
                IpAddr::from([one, two, three, 0])
            }
            IpAddr::V6(address) => {
                let [one, two, three, ..] = address.segments();
                IpAddr::from([one, two, three, 0, 0, 0, 0, 0])
            }
        }
    }
}

/// Mail with one text that arrived before a given moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHistory {
    pub print: TextPrint,
    pub count: u32,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
}
