use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use blitz_traits::net::Bytes;
use reqwest::{
    Client,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};
use tokio::runtime::Handle;
use url::{Host, Url};

use crate::resources::{PictureHandler, PictureLoader};

const LARGEST_FILE: usize = 10 * 1024 * 1024;
const CACHE_SIZE: usize = 48 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);
const REDIRECTS: usize = 5;

/// Downloads pictures without cookies or a referrer. Refuses addresses in the
/// local network: a message must not reach the user's router or printer.
pub struct RemotePictures {
    client: Client,
    runtime: Handle,
    cache: Arc<Mutex<Cache>>,
}

#[derive(Default)]
struct Cache {
    files: HashMap<Url, Bytes>,
    size: usize,
}

impl RemotePictures {
    pub fn new(runtime: Handle) -> reqwest::Result<Self> {
        let policy = Policy::custom(|attempt| {
            if attempt.previous().len() > REDIRECTS || !is_allowed(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        });
        let client = Client::builder()
            .user_agent("Mozilla/5.0")
            .referer(false)
            .redirect(policy)
            .timeout(TIMEOUT)
            .dns_resolver(PublicAddresses)
            .build()?;
        Ok(Self {
            client,
            runtime,
            cache: Arc::default(),
        })
    }
}

impl PictureLoader for RemotePictures {
    fn load(&self, url: Url, done: PictureHandler) {
        if !is_allowed(&url) {
            return done(None);
        }
        let known = lock(&self.cache).files.get(&url).cloned();
        if known.is_some() {
            return done(known);
        }
        let (client, cache) = (self.client.clone(), self.cache.clone());
        self.runtime.spawn(async move {
            let file = download(&client, url.clone()).await;
            if let Err(error) = &file {
                tracing::debug!(%error, "a picture did not load");
            }
            let file = file.ok().flatten();
            if let Some(file) = &file {
                lock(&cache).keep(url, file.clone());
            }
            // Decoding a picture would hold up the network.
            tokio::task::spawn_blocking(move || done(file));
        });
    }
}

impl Cache {
    fn keep(&mut self, url: Url, file: Bytes) {
        if self.size + file.len() > CACHE_SIZE {
            *self = Self::default();
        }
        self.size += file.len();
        self.files.insert(url, file);
    }
}

fn lock(cache: &Mutex<Cache>) -> MutexGuard<'_, Cache> {
    cache.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns nothing for a file that is too large.
async fn download(client: &Client, url: Url) -> reqwest::Result<Option<Bytes>> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    if !response.status().is_success() {
        return Ok(None);
    }
    let mut file = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if file.len() + chunk.len() > LARGEST_FILE {
            return Ok(None);
        }
        file.extend_from_slice(&chunk);
    }
    Ok(Some(file.into()))
}

/// Names are checked when they are resolved.
fn is_allowed(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(address)) => is_public(address.into()),
        Some(Host::Ipv6(address)) => is_public(address.into()),
        Some(Host::Domain(_)) => true,
        None => false,
    }
}

fn is_public(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            let [first, second, ..] = address.octets();
            // 100.64.0.0/10 belongs to providers and VPNs, 0.0.0.0/8 to this host.
            let is_shared = first == 100 && (64..128).contains(&second);
            !(address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_multicast()
                || address.is_broadcast()
                || first == 0
                || is_shared)
        }
        IpAddr::V6(address) => {
            !(address.is_loopback()
                || address.is_unspecified()
                || address.is_unique_local()
                || address.is_unicast_link_local()
                || address.is_multicast())
        }
    }
}

struct PublicAddresses;

impl Resolve for PublicAddresses {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if found.is_empty() {
                return Err("no public address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_cannot_reach_the_local_network() {
        let allowed = |url: &str| is_allowed(&Url::parse(url).expect("an address"));

        assert!(allowed("https://example.com/a.png") && allowed("http://93.184.216.34/a.png"));
        for local in [
            "http://192.168.1.1/reboot",
            "http://127.0.0.1:8080/",
            "http://2130706433/",
            "http://169.254.169.254/latest",
            "http://[::1]/",
            "http://[::ffff:10.0.0.1]/",
        ] {
            assert!(!allowed(local), "{local}");
        }
    }
}
