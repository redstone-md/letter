//! Where a link leads.

use super::within;
use crate::domain::organisation::registrable_or_self;

/// The registrable domain a link leads to, or its scheme when it leads to no
/// host.
pub(crate) fn link_domain(target: &str) -> String {
    let target = target.trim().to_lowercase();
    let target = target.as_str();
    if let Some(address) = target.strip_prefix("mailto:") {
        let address = address.split('?').next().unwrap_or_default();
        let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
        return format!("mailto:{}", registrable_or_self(domain));
    }
    let after_scheme = match target.split_once("://") {
        Some((_, rest)) => rest,
        None if target.starts_with("www.") => target,
        None => {
            let scheme = target.split(':').next().unwrap_or_default();
            return within(scheme, 20).to_owned();
        }
    };
    let host = after_scheme
        .split(['/', '?', '#', '\\'])
        .next()
        .unwrap_or_default();
    // What stands before "@" is a user name, a well-known trick.
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let without_port = host
        .rsplit_once(':')
        .filter(|(_, port)| port.chars().all(|sign| sign.is_ascii_digit()))
        .map_or(host, |(host, _)| host);
    registrable_or_self(without_port)
}
