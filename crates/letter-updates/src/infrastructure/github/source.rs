use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use futures::{StreamExt, stream};
use reqwest::{Client, RequestBuilder, Response, StatusCode, header};
use semver::Version;

use super::{hosts::redirects, listing, repository::Repository};
use crate::application::{
    delivery::read_short,
    ports::{Body, Listing, ReleaseSource, SourceError},
};

const CONNECT: Duration = Duration::from_secs(10);
/// A slow line that still moves is not cut.
const SILENCE: Duration = Duration::from_secs(60);
/// Twenty releases with the longest notes that GitHub takes.
const LISTING_LIMIT: usize = 4 * 1024 * 1024;

/// Asks the public interface of GitHub, without an account.
pub struct GitHub {
    repository: Repository,
    client: Client,
}

impl GitHub {
    pub fn new(repository: Repository) -> Result<Self, SourceError> {
        let client = Client::builder()
            // GitHub answers nobody without a name.
            .user_agent("Letter")
            .referer(false)
            .redirect(redirects(repository.is_local()))
            .connect_timeout(CONNECT)
            .read_timeout(SILENCE)
            .build()
            .map_err(broken)?;
        Ok(Self { repository, client })
    }

    async fn send(request: RequestBuilder) -> Result<Response, SourceError> {
        let response = request.send().await.map_err(|error| {
            let reason = reason(&error);
            if error.is_connect() {
                SourceError::Unreachable(reason)
            } else {
                SourceError::Broken(reason)
            }
        })?;
        match response.status() {
            status if status.is_success() || status == StatusCode::NOT_MODIFIED => Ok(response),
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => Err(SourceError::Busy {
                until: rest_of(&response),
            }),
            status => Err(SourceError::Status(status.as_u16())),
        }
    }
}

#[async_trait]
impl ReleaseSource for GitHub {
    async fn releases(&self, mark: Option<&str>) -> Result<Listing, SourceError> {
        let mut request = self
            .client
            .get(self.repository.listing())
            .header(header::ACCEPT, "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28");
        if let Some(mark) = mark {
            request = request.header(header::IF_NONE_MATCH, mark);
        }
        let response = Self::send(request).await?;
        if response.status() == StatusCode::NOT_MODIFIED {
            // One that was not asked for would leave Letter without a list.
            return match mark {
                Some(_) => Ok(Listing::Unchanged),
                None => Err(SourceError::Status(StatusCode::NOT_MODIFIED.as_u16())),
            };
        }
        let new_mark = text_of(&response, header::ETAG.as_str());
        let text = read_short(pieces(response), "the list of releases", LISTING_LIMIT).await?;
        Ok(Listing::New {
            mark: new_mark,
            releases: listing::read(&text)?,
        })
    }

    async fn open(&self, version: &Version, name: &str) -> Result<Body, SourceError> {
        let request = self.client.get(self.repository.file(version, name));
        let response = Self::send(request).await?;
        if response.status() == StatusCode::NOT_MODIFIED {
            return Err(SourceError::Status(StatusCode::NOT_MODIFIED.as_u16()));
        }
        Ok(pieces(response))
    }
}

fn pieces(response: Response) -> Body {
    stream::try_unfold(response, |mut response| async move {
        let piece = response.chunk().await;
        Ok(piece
            .map_err(|error| SourceError::Broken(reason(&error)))?
            .map(|piece| (piece, response)))
    })
    .boxed()
}

fn text_of(response: &Response, name: &str) -> Option<String> {
    let value = response.headers().get(name)?;
    value.to_str().ok().map(str::to_owned)
}

/// When GitHub wants to be asked again.
fn rest_of(response: &Response) -> Option<DateTime<Utc>> {
    let number = |name| text_of(response, name)?.parse::<i64>().ok();
    if let Some(seconds) = number("retry-after") {
        return Utc::now().checked_add_signed(TimeDelta::try_seconds(seconds)?);
    }
    DateTime::from_timestamp(number("x-ratelimit-reset")?, 0)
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
