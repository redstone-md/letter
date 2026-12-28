use std::{borrow::Borrow, collections::HashMap, hash::Hash, time::Instant};

use mail_auth::{DnsCache, DnsError, Error, NoCache, ResolverCache, TxtRecord, dkim::DomainKey};

/// The keys that were fetched for one message, by their name in DNS. Every
/// other name counts as not reachable, so that nobody goes and asks for it.
#[derive(Default)]
pub(super) struct Keys(HashMap<Box<str>, TxtRecord>);

impl Keys {
    pub fn new(records: impl IntoIterator<Item = (Box<str>, TxtRecord)>) -> Self {
        Self(records.into_iter().collect())
    }

    pub fn key(&self, name: &str) -> Option<&DomainKey> {
        match self.0.get(name)? {
            TxtRecord::DomainKey(key) => Some(key),
            _ => None,
        }
    }
}

impl ResolverCache<Box<str>, TxtRecord> for Keys {
    fn get<Q>(&self, name: &Q) -> Option<TxtRecord>
    where
        Box<str>: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let unknown = || TxtRecord::Error(Error::Dns(DnsError::Resolver("not asked".into())));
        Some(self.0.get(name).cloned().unwrap_or_else(unknown))
    }

    fn remove<Q>(&self, _: &Q) -> Option<TxtRecord>
    where
        Box<str>: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        None
    }

    /// Never needed: every name has an answer here.
    fn insert(&self, _: Box<str>, _: TxtRecord, _: Instant) {}
}

impl DnsCache for Keys {
    type Txt = Self;
    type Mx = NoCache;
    type Ipv4 = NoCache;
    type Ipv6 = NoCache;
    type Ptr = NoCache;

    fn txt(&self) -> Option<&Self> {
        Some(self)
    }

    fn mx(&self) -> Option<&NoCache> {
        None
    }

    fn ipv4(&self) -> Option<&NoCache> {
        None
    }

    fn ipv6(&self) -> Option<&NoCache> {
        None
    }

    fn ptr(&self) -> Option<&NoCache> {
        None
    }
}
