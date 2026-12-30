use std::time::Duration;

use async_trait::async_trait;
use futures::{StreamExt, stream};
use reqwest::{Client, redirect::Policy};

use super::address::{UpdateAddress, is_loopback};
use crate::application::ports::{Body, SourceError, UpdateSource};

const CONNECT: Duration = Duration::from_secs(10);
/// A slow line that still moves is not cut.
const SILENCE: Duration = Duration::from_secs(60);
const MOST_REDIRECTS: usize = 5;

/// Fetches releases from a web server. A request holds the name of a file and
/// the word "Letter", nothing about the user or the program.
pub struct HttpSource {
    address: UpdateAddress,
    client: Client,
}

impl HttpSource {
    pub fn new(address: UpdateAddress) -> Result<Self, SourceError> {
        let is_local = address.is_local();
        // Release pages answer with the address of a store. It may be on
        // another host, but never without encryption.
        let redirects = Policy::custom(move |attempt| {
            let is_allowed =
                attempt.url().scheme() == "https" || is_local && is_loopback(attempt.url());
            if !is_allowed {
                attempt.error("redirected to an address without encryption")
            } else if attempt.previous().len() > MOST_REDIRECTS {
                attempt.error("redirected too often")
            } else {
                attempt.follow()
            }
        });
        let client = Client::builder()
            .user_agent("Letter")
            .referer(false)
            .redirect(redirects)
            .connect_timeout(CONNECT)
            .read_timeout(SILENCE)
            .build()
            .map_err(broken)?;
        Ok(Self { address, client })
    }
}

#[async_trait]
impl UpdateSource for HttpSource {
    async fn open(&self, name: &str) -> Result<Body, SourceError> {
        let url = self.address.file(name).map_err(broken)?;
        let response = self.client.get(url.clone()).send().await.map_err(|error| {
            // Behind a redirect somebody has answered already.
            let is_first = error.url() == Some(&url);
            let reason = reason(&error);
            if error.is_connect() && is_first {
                SourceError::Unreachable(reason)
            } else {
                SourceError::Broken(reason)
            }
        })?;
        if !response.status().is_success() {
            return Err(SourceError::Status(response.status().as_u16()));
        }
        let pieces = stream::try_unfold(response, |mut response| async move {
            let piece = response.chunk().await;
            Ok(piece
                .map_err(|error| SourceError::Broken(reason(&error)))?
                .map(|piece| (piece, response)))
        });
        Ok(pieces.boxed())
    }
}

fn broken(error: impl std::error::Error) -> SourceError {
    SourceError::Broken(reason(&error))
}

/// The cause is in the last of the errors, not in the first.
fn reason(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(cause) = next {
        text = cause.to_string();
        next = cause.source();
    }
    text
}
