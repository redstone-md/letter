//! The one-click request of RFC 8058 over HTTPS.

use std::{error::Error, net::SocketAddr, time::Duration};

use futures::{FutureExt, future::BoxFuture};
use letter_core::is_public_address;
use reqwest::{
    Client, ClientBuilder, StatusCode,
    dns::{Addrs, Name, Resolve, Resolving},
    header::CONTENT_TYPE,
    redirect::{Action, Attempt, Policy},
};
use thiserror::Error;
use tokio::net::lookup_host;
use url::Url;

use crate::{
    application::ports::unsubscribing::OneClick,
    domain::unsubscribe::{UnsubscribeResult, offers::is_request_target},
};

const CONNECT: Duration = Duration::from_secs(15);
const TIMEOUT: Duration = Duration::from_secs(30);
const REDIRECTS: usize = 3;
const FORM: &str = "application/x-www-form-urlencoded";
/// All that the RFC allows to say.
const BODY: &str = "List-Unsubscribe=One-Click";

/// Asks the server of a newsletter to stop. The request bears no cookie, no
/// login and no name of this program, and goes nowhere but to the server that
/// was named: past the proxies of the system, for those would look the name up
/// themselves, and never into the local network.
pub struct HttpsOneClick {
    client: Client,
}

impl HttpsOneClick {
    pub fn new() -> reqwest::Result<Self> {
        Self::build(Client::builder().dns_resolver(PublicServers))
    }

    fn build(client: ClientBuilder) -> reqwest::Result<Self> {
        let client = client
            .https_only(true)
            .no_proxy()
            .referer(false)
            .redirect(Policy::custom(redirect))
            .connect_timeout(CONNECT)
            .timeout(TIMEOUT)
            .build()?;
        Ok(Self { client })
    }

    async fn post(&self, url: Url) -> UnsubscribeResult {
        let request = self.client.post(url).header(CONTENT_TYPE, FORM).body(BODY);
        // The page behind the answer is not read.
        match request.send().await {
            Ok(answer) => outcome(answer.status()),
            Err(error) => failure(&error),
        }
    }
}

impl OneClick for HttpsOneClick {
    fn request(&self, url: Url) -> BoxFuture<'_, UnsubscribeResult> {
        self.post(url).boxed()
    }
}

/// The RFC forbids senders to redirect. A server that only moved the page may
/// say so, with the codes that keep the request what it is; every other answer
/// would lead the user's click to somebody the signature does not speak of.
fn redirect(attempt: Attempt<'_>) -> Action {
    let keeps_request = matches!(
        attempt.status(),
        StatusCode::TEMPORARY_REDIRECT | StatusCode::PERMANENT_REDIRECT
    );
    let first = attempt.previous().first().and_then(Url::host_str);
    let is_same_server = first.is_some() && first == attempt.url().host_str();
    if keeps_request
        && is_same_server
        && is_request_target(attempt.url())
        && attempt.previous().len() <= REDIRECTS
    {
        attempt.follow()
    } else {
        attempt.stop()
    }
}

fn outcome(status: StatusCode) -> UnsubscribeResult {
    if status.is_success() {
        UnsubscribeResult::Requested
    } else {
        UnsubscribeResult::Refused {
            reason: format!("the server answered {status}"),
        }
    }
}

fn failure(error: &reqwest::Error) -> UnsubscribeResult {
    // The outer errors only repeat the address, which names the user.
    let reason = causes(error).last().unwrap_or(error).to_string();
    if causes(error).any(|cause| cause.is::<NotPublic>()) {
        UnsubscribeResult::Refused { reason }
    } else if error.is_connect() {
        UnsubscribeResult::NotNow { reason }
    } else {
        UnsubscribeResult::Unclear { reason }
    }
}

/// An error, what caused it, and so on.
fn causes(error: &reqwest::Error) -> impl Iterator<Item = &(dyn Error + 'static)> + '_ {
    let first: &(dyn Error + 'static) = error;
    std::iter::successors(Some(first), |error| (*error).source())
}

#[derive(Debug, Error)]
#[error("the address of the newsletter leads into a local network")]
struct NotPublic;

/// Names as this computer knows them. One local address among them is enough
/// to refuse the name.
struct PublicServers;

impl Resolve for PublicServers {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = lookup_host((name.as_str(), 0)).await?.collect();
            if !found.iter().all(|address| is_public_address(address.ip())) {
                return Err(NotPublic.into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests;
