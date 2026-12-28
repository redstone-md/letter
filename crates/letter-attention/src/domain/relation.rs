//! Known organisation, known person or new, as of the arrival of a message.

use std::net::IpAddr;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::PortError;

use super::organisation::Identity;
use crate::{
    model::{evidence::Evidence, history::SenderHistory, parties::Party, sender::Relation},
    ports::history::History,
};

/// Fewer mails, or mails of fewer days, can be prepared by a stranger.
const ENOUGH_MAILS: u32 = 3;
const ENOUGH_TIME: TimeDelta = TimeDelta::days(14);
/// Less read mail than this cannot show a relation of 14 days reliably.
const SHORT_HISTORY: TimeDelta = TimeDelta::days(90);

/// Earlier mail of a sender in all mailboxes.
#[derive(Debug, Default)]
pub(super) struct Past {
    pub party: SenderHistory,
    /// Of the visible address alone.
    pub address: SenderHistory,
    /// The account was read back for less than 90 days before the message.
    is_short: bool,
}

impl Past {
    pub fn ask(
        evidence: &Evidence,
        party: &Party,
        address: &str,
        history: &dyn History,
    ) -> Result<Self, PortError> {
        let before = evidence.seen_from();
        let read_back_to = history.read_back_to(evidence.account())?;
        Ok(Self {
            party: history.party(party, before)?,
            address: history.address(address, before)?,
            is_short: read_back_to.is_none_or(|date| before - date < SHORT_HISTORY),
        })
    }
}

impl SenderHistory {
    /// Enough mail over enough time to speak of a habit.
    pub(super) fn has_grown(&self) -> bool {
        is_grown(self.count, self.first_seen, self.last_seen)
    }
}

/// `network` is where the message came from, see `sender::last_hop`.
pub(super) fn relation(
    evidence: &Evidence,
    identity: &Identity,
    past: &Past,
    network: Option<IpAddr>,
) -> Relation {
    if past.address.written_to > 0 {
        return Relation::KnownPerson {
            times_written: past.address.written_to,
        };
    }
    // At a public provider only the address counts, and only if it was written
    // to: everybody can send three mails.
    if let Party::Person(_) = identity.party {
        return Relation::New;
    }
    let is_important = identity
        .organisation
        .as_ref()
        .is_some_and(|organisation| organisation.is_important);
    let party = &past.party;
    let is_proven_often = is_grown(party.proven, party.first_proven, party.last_proven);
    let is_known = is_important
        || party.written_to > 0
        || is_proven_often
        || past.is_short && party.proven > 0
        || evidence.receiver.has_no_results
            && network.is_some_and(|network| came_this_way(party, network));
    if is_known {
        Relation::KnownOrganisation
    } else {
        Relation::New
    }
}

/// Where the server checks nothing, the same way as before has to do.
fn came_this_way(party: &SenderHistory, address: IpAddr) -> bool {
    party.networks.iter().any(|(network, count, first, last)| {
        network_of(*network) == network_of(address) && is_grown(*count, Some(*first), Some(*last))
    })
}

fn is_grown(count: u32, first: Option<DateTime<Utc>>, last: Option<DateTime<Utc>>) -> bool {
    count >= ENOUGH_MAILS
        && matches!((first, last), (Some(first), Some(last)) if last - first >= ENOUGH_TIME)
}

/// The /24 or /48 an address belongs to.
fn network_of(address: IpAddr) -> IpAddr {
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
