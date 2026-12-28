use std::time::Duration;

use hickory_resolver::{Resolver, proto::rr::RData};

use crate::domain::provider::{MailProvider, domain_of};

const LOOKUP_LIMIT: Duration = Duration::from_secs(6);

/// Finds out who hosts the mail of a domain.
#[derive(Debug, Default)]
pub struct ProviderDiscovery;

impl ProviderDiscovery {
    /// Asks the DNS server of this computer, and only for the domain. An unknown
    /// service and a failed lookup both leave the servers to the user.
    pub async fn find(&self, address: &str) -> Option<&'static MailProvider> {
        if let Some(known) = MailProvider::of_address(address) {
            return Some(known);
        }
        let domain = domain_of(address);
        let exchanges = tokio::time::timeout(LOOKUP_LIMIT, Self::exchanges(&domain));
        match exchanges.await {
            Ok(Ok(names)) => names
                .iter()
                .find_map(|name| MailProvider::of_exchange(name)),
            Ok(Err(error)) => {
                tracing::debug!(%error, "cannot look up the mail exchange");
                None
            }
            Err(_) => None,
        }
    }

    async fn exchanges(domain: &str) -> Result<Vec<String>, hickory_resolver::net::NetError> {
        let resolver = Resolver::builder_tokio()?.build()?;
        // The final dot keeps the resolver from trying local domains.
        let answer = resolver.mx_lookup(format!("{domain}.")).await?;
        let names = answer.answers().iter().filter_map(|record| {
            if let RData::MX(exchange) = &record.data {
                Some(exchange.exchange.to_string())
            } else {
                None
            }
        });
        Ok(names.collect())
    }
}
