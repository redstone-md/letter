use async_trait::async_trait;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures::stream::BoxStream;
use semver::Version;
use thiserror::Error;

use crate::domain::release::Release;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SourceError {
    /// Nobody was reached, so nobody was asked.
    #[error("the update server cannot be reached: {0}")]
    Unreachable(String),
    #[error("the connection to the update server broke: {0}")]
    Broken(String),
    /// Everybody behind one internet address shares a number of questions.
    #[error("the update server answers no more questions for now")]
    Busy { until: Option<DateTime<Utc>> },
    #[error("the update server answered with status {0}")]
    Status(u16),
    #[error("{what} is larger than {limit} bytes")]
    TooLarge { what: &'static str, limit: usize },
    #[error("the answer of the update server cannot be read: {0}")]
    Unreadable(String),
}

/// The content of a file, in the pieces it comes in.
pub type Body = BoxStream<'static, Result<Bytes, SourceError>>;

/// What a server says about its releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    /// The same as when it gave the mark that it was asked with.
    Unchanged,
    New {
        /// To ask with next time.
        mark: Option<String>,
        releases: Vec<Release>,
    },
}

/// Where releases lie. It may be slow, lie or never end.
#[async_trait]
pub trait ReleaseSource: Send + Sync {
    async fn releases(&self, mark: Option<&str>) -> Result<Listing, SourceError>;

    /// Opens a file of a release. Whoever reads it limits its size.
    async fn open(&self, version: &Version, name: &str) -> Result<Body, SourceError>;
}

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}
