use async_trait::async_trait;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures::stream::BoxStream;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SourceError {
    /// Nobody was reached, so nobody was asked.
    #[error("the update server cannot be reached: {0}")]
    Unreachable(String),
    #[error("the connection to the update server broke: {0}")]
    Broken(String),
    #[error("the update server answered with status {0}")]
    Status(u16),
}

/// The content of a file, in the pieces it comes in.
pub type Body = BoxStream<'static, Result<Bytes, SourceError>>;

/// Where releases lie. It is not trusted: it may be slow, lie or never end.
#[async_trait]
pub trait UpdateSource: Send + Sync {
    /// Opens the file of this name. Whoever reads it limits its size.
    async fn open(&self, name: &str) -> Result<Body, SourceError>;
}

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}
