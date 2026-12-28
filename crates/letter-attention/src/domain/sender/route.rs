//! Which header lines the user's own servers wrote.
//!
//! Servers write at the top. The border server is the one that took the
//! message from outside; its line and everything above it are genuine, and its
//! results may stand right below its line. Everything from the next `Received`
//! down was brought along by the message.

use std::net::IpAddr;

use letter_core::{Hop, TraceLine};

use super::provider::{Place, Provider};
use crate::{domain::organisation::is_same_owner, model::evidence::Evidence};

/// Honest mail has about ten lines. More are not worth the work.
pub(super) const MOST_LINES: usize = 200;

/// The way of a message, cut at the border server.
pub(super) struct Route<'a> {
    pub border: &'a Hop,
    /// Written by the user's servers after the border: nobody else can write
    /// here.
    pub above: &'a [TraceLine],
    /// Between the border's line and the next `Received`: results of the
    /// border server, and whatever headers the sender put on top.
    pub below: &'a [TraceLine],
    /// The claimed way before the border.
    pub earlier: &'a [TraceLine],
}

impl<'a> Route<'a> {
    /// `None` when the message shows no arrival from outside.
    pub fn of(evidence: &'a Evidence, provider: Provider, servers: &[String]) -> Option<Self> {
        let trace = &evidence.content.trace;
        let trace = trace.get(..MOST_LINES).unwrap_or(trace);
        let hops: Vec<(usize, &Hop)> = trace
            .iter()
            .enumerate()
            .filter_map(|(index, line)| match line {
                TraceLine::Received(hop) => Some((index, hop)),
                _ => None,
            })
            .collect();
        let at = hops.iter().enumerate().find_map(|(at, (_, hop))| {
            let next = hops.get(at + 1).map(|(_, hop)| *hop);
            match provider.place_of(hop) {
                Place::Border => Some(Some(at)),
                Place::Inside => None,
                Place::Foreign => Some(None),
                Place::Unknown => (!is_handed_on(hop, next, servers)).then_some(Some(at)),
            }
        })??;
        let (index, border) = *hops.get(at)?;
        let end = hops.get(at + 1).map_or(trace.len(), |(index, _)| *index);
        Some(Self {
            border,
            above: trace.get(..index)?,
            below: trace.get(index + 1..end)?,
            earlier: trace.get(end..)?,
        })
    }

    /// The address the message came from, if it tells senders apart. A relay
    /// of the user's own provider would make every sender look alike.
    pub fn network_evidence(&self) -> Option<IpAddr> {
        let address = self.border.address?.to_canonical();
        let is_own_relay = matches!(
            (&self.border.from, &self.border.by),
            (Some(from), Some(by)) if is_same_owner(from, by)
        );
        (!is_private(address) && !is_own_relay).then_some(address)
    }
}

/// Whether the message was only moved inside one provider at this line.
///
/// The name in `from` is what the other side calls itself, so it never counts
/// against a public address.
fn is_handed_on(hop: &Hop, next: Option<&Hop>, servers: &[String]) -> bool {
    match hop.address.map(|address| address.to_canonical()) {
        Some(address) if address.is_loopback() => true,
        Some(address) if is_private(address) => {
            let is_result_server = hop.by.as_ref().is_some_and(|by| servers.contains(by));
            let is_neighbour = matches!(
                (&hop.from, &hop.by, next.and_then(|next| next.by.as_ref())),
                (Some(from), Some(by), Some(writer)) if from == writer && is_same_owner(from, by)
            );
            !is_result_server && is_neighbour
        }
        Some(_) => false,
        None => is_local(hop),
    }
}

/// A line without an address that names nobody else, such as the delivery
/// from Postfix to Dovecot.
pub(super) fn is_local(hop: &Hop) -> bool {
    hop.from.as_deref().is_none_or(|from| {
        from == "localhost" || from.starts_with("localhost.") || Some(from) == hop.by.as_deref()
    })
}

pub(super) fn is_private(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            // 100.64.0.0/10 is shared behind the NAT of a provider.
            let is_shared = matches!(address.octets(), [100, 64..=127, ..]);
            address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_unspecified()
                || is_shared
        }
        IpAddr::V6(address) => {
            address.is_loopback()
                || address.is_unspecified()
                || address.is_unique_local()
                || address.is_unicast_link_local()
        }
    }
}
