//! Who a domain belongs to.

/// The part of a domain that somebody registered; `None` for a name that is
/// none, such as an address.
pub(crate) fn registered(domain: &str) -> Option<String> {
    psl::domain_str(&domain.trim_end_matches('.').to_lowercase()).map(str::to_owned)
}

/// The same for the domain of an address.
pub(crate) fn registered_of(email: &str) -> Option<String> {
    registered(email.rsplit_once('@')?.1)
}
