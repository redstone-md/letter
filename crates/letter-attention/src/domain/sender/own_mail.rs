//! Mail that comes from the user's own machines or through own forwarders.

use std::net::IpAddr;

use letter_core::{AddressPattern, Hop, PortError, TraceLine};

use super::{
    checks::Checks,
    route::{MOST_LINES, Route, is_local},
};
use crate::{
    domain::organisation::{domain_of, is_public_domain, is_same_owner},
    model::{
        evidence::Evidence,
        parties::{ObjectKind, OwnObject},
    },
    ports::ledger::Ledger,
};

/// Whether the message was written on a host the user marked as an own one and
/// claims to come from there.
///
/// A host is recognised by its address, because a name in `Received` is only
/// what the other side calls itself.
pub(super) fn is_from_own_host(
    evidence: &Evidence,
    route: Option<&Route<'_>>,
    domain: &str,
    ledger: &dyn Ledger,
) -> Result<bool, PortError> {
    let hops = |lines: &[TraceLine]| {
        let hops = lines.iter().take(MOST_LINES).filter_map(|line| match line {
            TraceLine::Received(hop) => Some(hop.clone()),
            _ => None,
        });
        hops.collect::<Vec<Hop>>()
    };
    let trace = hops(&evidence.content.trace);
    let Some(newest) = trace.first() else {
        return Ok(false);
    };
    let objects = ledger.own_objects()?;
    let is_own = |address: IpAddr| {
        objects.iter().any(|object| {
            object.kind == ObjectKind::Address
                && object.value.trim().parse() == Ok(address.to_canonical())
        })
    };
    // An own host that only passes on what strangers sent proves nothing.
    let stayed_inside = |hops: &[Hop]| {
        hops.iter().all(|hop| {
            hop.address.map_or_else(
                || is_local(hop),
                |address| address.to_canonical().is_loopback() || is_own(address),
            )
        })
    };
    let is_origin = match route {
        Some(route) => {
            route.border.address.is_some_and(is_own) && stayed_inside(&hops(route.earlier))
        }
        // Never came from outside: written on the mail server itself, which
        // names itself in the newest line.
        None => {
            stayed_inside(&trace)
                && newest.by.as_deref().is_some_and(|server| {
                    objects
                        .iter()
                        .any(|object| object.kind == ObjectKind::Host && names(object, server))
                })
        }
    };
    Ok(is_origin && claims_own_name(domain, &objects, &evidence.receiver.own_addresses))
}

/// Whether a full name belongs to a host given as `web-1` or in full.
fn names(host: &OwnObject, name: &str) -> bool {
    name.strip_prefix(host.value.trim().to_lowercase().as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// An own web server that was broken into may still not speak for a bank.
fn claims_own_name(domain: &str, objects: &[OwnObject], addresses: &[AddressPattern]) -> bool {
    let is_nobody = !domain.contains('.') || domain == "localhost.localdomain";
    is_nobody
        || objects.iter().any(|object| match object.kind {
            ObjectKind::Address => false,
            ObjectKind::Domain => is_same_owner(&object.value, domain),
            ObjectKind::Host => names(object, domain),
        })
        || addresses.iter().any(|pattern| {
            let own = match pattern {
                AddressPattern::Exact(address) => domain_of(address),
                AddressPattern::Domain(domain) => Some(domain.clone()),
            };
            own.is_some_and(|own| !is_public_domain(&own) && is_same_owner(&own, domain))
        })
}

/// Whether the message came through an address the user marked as an own
/// forwarder. Forwarding breaks the checks of honest mail.
pub(super) fn is_forwarded(
    evidence: &Evidence,
    route: Option<&Route<'_>>,
    checks: &Checks,
) -> bool {
    let content = &evidence.content;
    let own_mailbox = evidence.receiver.own_addresses.first();
    let forwarders = evidence.receiver.forwarders.iter().filter(|forwarder| {
        // The mailbox of the forwarder itself is where the mail was sent to.
        !matches!(own_mailbox, Some(AddressPattern::Exact(own)) if own == *forwarder)
    });
    let came_from = |domain: &str| {
        let by_name = route.and_then(|route| route.border.from.as_deref());
        [by_name, checks.envelope()]
            .into_iter()
            .flatten()
            .any(|name| is_same_owner(name, domain))
    };
    forwarders.into_iter().any(|forwarder| {
        let is_visible = content
            .recipients()
            .any(|recipient| recipient.is(forwarder));
        content.delivered_to.contains(forwarder)
            || content.sender().is(forwarder)
            // A name in To alone is chosen by the sender.
            || is_visible && domain_of(forwarder).is_some_and(|domain| came_from(&domain))
    })
}
