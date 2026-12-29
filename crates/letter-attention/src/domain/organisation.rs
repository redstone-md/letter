//! Who a visible address belongs to: a person at a public mail provider, or
//! the organisation behind the registrable domain.

use std::net::IpAddr;

use letter_core::{PortError, is_public_provider};

use crate::{
    model::parties::{Organisation, OrganisationId, Party},
    ports::ledger::Ledger,
};

/// The longest name the domain system knows.
const LONGEST_DOMAIN: usize = 253;

/// A sender as the user's decisions know it.
pub(crate) struct Identity {
    pub party: Party,
    /// What is stored about the organisation, if anything is.
    pub organisation: Option<Organisation>,
}

/// Finds the party of an address, with the domains the user joined.
pub(crate) fn identify(email: &str, ledger: &dyn Ledger) -> Result<Identity, PortError> {
    let domain = domain_of(email);
    let Some(domain) = domain.map(|domain| registrable_domain(&domain).unwrap_or(domain)) else {
        return Ok(Identity::person(email));
    };
    if is_public_provider(&domain) {
        return Ok(Identity::person(email));
    }
    let organisation = ledger.organisation(&domain)?;
    let id = organisation
        .as_ref()
        .map_or_else(|| OrganisationId::new(&domain), |known| known.id.clone());
    Ok(Identity {
        party: Party::Organisation(id),
        organisation,
    })
}

impl Identity {
    fn person(email: &str) -> Self {
        Self {
            party: Party::Person(email.trim().to_lowercase()),
            organisation: None,
        }
    }
}

/// The lowercase domain of an address, `None` when there is no usable one.
pub(crate) fn domain_of(email: &str) -> Option<String> {
    let (_, domain) = email.rsplit_once('@')?;
    clean(domain)
}

/// The part of a domain that somebody registered: `host.example` for
/// `mail.abuse.host.example`. `None` for public suffixes, single names and
/// numbers.
pub(crate) fn registrable_domain(name: &str) -> Option<String> {
    let name = clean(name)?;
    if name.parse::<IpAddr>().is_ok() {
        return None;
    }
    psl::domain_str(&name).map(str::to_owned)
}

/// The names of a host in front of the registered domain: `attic` of
/// `root@attic.home.example`. The address says already which host writes, so
/// its name in the text is no news.
pub(crate) fn host_labels(email: &str) -> impl Iterator<Item = &str> {
    let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain);
    let registered = registrable_domain(domain).map_or(domain.len(), |it| it.len());
    let host = domain.get(..domain.len().saturating_sub(registered));
    let labels = host.unwrap_or_default().split('.');
    labels.filter(|label| !label.is_empty())
}

/// The same for a comparison that needs some name in every case: an address
/// made of numbers and a single name stand for themselves.
pub fn registrable_or_self(host: &str) -> String {
    registrable_domain(host).unwrap_or_else(|| host.trim_end_matches('.').to_lowercase())
}

/// Whether two domains were registered by the same owner. Names without a
/// registrable part, such as `web-1`, have to be equal.
pub(crate) fn is_same_owner(one: &str, other: &str) -> bool {
    match (registrable_domain(one), registrable_domain(other)) {
        (Some(one), Some(other)) => one == other,
        (None, None) => clean(one).is_some_and(|one| Some(one) == clean(other)),
        _ => false,
    }
}

pub(crate) fn is_public_domain(domain: &str) -> bool {
    registrable_domain(domain).is_some_and(|domain| is_public_provider(&domain))
}

fn clean(domain: &str) -> Option<String> {
    let domain = domain.trim().trim_end_matches('.').to_lowercase();
    let is_name = domain.len() <= LONGEST_DOMAIN
        && domain.split('.').all(|label| !label.is_empty())
        && domain
            .chars()
            .all(|letter| letter.is_alphanumeric() || matches!(letter, '.' | '-' | '_'));
    is_name.then_some(domain)
}
