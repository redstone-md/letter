//! Keys of senders from DNS. The resolver keeps them as long as the sender
//! allows and no longer: a replaced key makes genuine mail look forged.

use std::{
    net::{IpAddr, SocketAddr},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use futures::future::join_all;
use hickory_resolver::{
    config::{ConnectionConfig, NameServerConfig, ResolverConfig, ResolverOpts},
    net::NetError,
    system_conf::read_system_conf,
};
use mail_auth::{DnsError, Error, MessageAuthenticator, NoCache, TxtRecord, dkim::DomainKey};
use tokio::time::timeout;

/// For all keys of one message together, because its analysis waits for them.
const PATIENCE: Duration = Duration::from_secs(5);
/// Holds while DNS seems to be gone, so that a day's mail does not stand still.
/// It is still enough for a resolver that works: broken domains in a row of
/// spam look the same, and the genuine message behind them needs its key.
const SHORT_PATIENCE: Duration = Duration::from_secs(2);
/// So many messages in a row without any answer mean that DNS is gone.
const SILENT_MESSAGES: u32 = 10;

/// Where the keys of senders are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsServers {
    /// The ones this computer uses for everything else.
    System,
    At(SocketAddr),
}

pub(super) struct KeyDirectory {
    servers: DnsServers,
    client: Mutex<Option<Client>>,
    silent_messages: AtomicU32,
}

/// Asks the servers it was made for, and holds the keys.
struct Client {
    asks: Vec<IpAddr>,
    authenticator: MessageAuthenticator,
}

impl KeyDirectory {
    pub fn new(servers: DnsServers) -> Self {
        Self {
            servers,
            client: Mutex::new(None),
            silent_messages: AtomicU32::new(0),
        }
    }

    /// For checks that have their keys and must not ask anybody.
    pub fn without_servers() -> Result<MessageAuthenticator, NetError> {
        MessageAuthenticator::new(
            ResolverConfig::from_name_servers(Vec::new()),
            ResolverOpts::default(),
        )
    }

    /// Asks for all names at once. Every name gets a record, which may be an
    /// error.
    pub async fn fetch(&self, mut names: Vec<Box<str>>) -> Vec<(Box<str>, TxtRecord)> {
        names.sort_unstable();
        names.dedup();
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => {
                tracing::warn!(%error, "the DNS servers of this computer are unknown");
                let failed = |name| (name, no_answer(&error.to_string()));
                return names.into_iter().map(failed).collect();
            }
        };
        let is_silent = self.silent_messages.load(Ordering::Relaxed) >= SILENT_MESSAGES;
        let patience = if is_silent { SHORT_PATIENCE } else { PATIENCE };
        let records = join_all(names.into_iter().map(|name| async {
            let asked = client.txt_lookup::<DomainKey>(&name, None::<&NoCache>);
            let record = match timeout(patience, asked).await {
                Ok(Ok(key)) => TxtRecord::DomainKey(key),
                Ok(Err(error)) => TxtRecord::Error(error),
                Err(_) => no_answer("timeout"),
            };
            (name, record)
        }))
        .await;
        self.note(records.iter().any(|(_, record)| is_answer(record)));
        records
    }

    /// Made again when the computer has other servers than before: after a
    /// change of the network the old ones often do not answer any more.
    fn client(&self) -> Result<MessageAuthenticator, NetError> {
        let mut client = self.client.lock().unwrap_or_else(PoisonError::into_inner);
        let (config, mut options) = match self.servers {
            DnsServers::System => read_system_conf()?,
            DnsServers::At(address) => (only(address), ResolverOpts::default()),
        };
        let asks: Vec<_> = config.name_servers().iter().map(|one| one.ip).collect();
        if let Some(client) = &*client
            && client.asks == asks
        {
            return Ok(client.authenticator.clone());
        }
        // Two tries fit into the patience for a message.
        options.timeout = options.timeout.min(PATIENCE / 3);
        let authenticator = MessageAuthenticator::new(config, options)?;
        self.silent_messages.store(0, Ordering::Relaxed);
        *client = Some(Client {
            asks,
            authenticator: authenticator.clone(),
        });
        Ok(authenticator)
    }

    fn note(&self, was_answered: bool) {
        if was_answered {
            self.silent_messages.store(0, Ordering::Relaxed);
        } else {
            self.silent_messages.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn only(address: SocketAddr) -> ResolverConfig {
    let connections = [ConnectionConfig::udp(), ConnectionConfig::tcp()]
        .map(|mut connection| {
            connection.port = address.port();
            connection
        })
        .into();
    ResolverConfig::from_name_servers(vec![NameServerConfig::new(address.ip(), true, connections)])
}

fn no_answer(reason: &str) -> TxtRecord {
    TxtRecord::Error(Error::Dns(DnsError::Resolver(reason.to_owned())))
}

/// "There is no such key" is an answer too.
fn is_answer(record: &TxtRecord) -> bool {
    !matches!(record, TxtRecord::Error(Error::Dns(DnsError::Resolver(_))))
}
