use chrono::{DateTime, Utc};
use letter_core::{MessageKey, PortError};

/// The source of a message in Needs me, Unclear or Later, held whatever the
/// server does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptCopy {
    pub key: MessageKey,
    /// RFC 5322 bytes, uncompressed.
    pub source: Vec<u8>,
    /// False above 25 MB, when only text and file names are kept, and while
    /// the rest was not read yet.
    pub is_complete: bool,
    /// When the provider will empty the folder the message lies in.
    pub server_deletes_at: Option<DateTime<Utc>>,
}

pub trait KeptCopies: Send + Sync {
    /// Keeps a copy, replacing one that is less complete, and cancels a
    /// planned release.
    fn keep(&self, copy: &KeptCopy) -> Result<(), PortError>;

    fn copy(&self, key: &MessageKey) -> Result<Option<KeptCopy>, PortError>;

    fn has(&self, key: &MessageKey) -> Result<bool, PortError>;

    /// Lets go of a copy at a date, 30 days after its item was settled.
    fn release_at(&self, key: &MessageKey, date: DateTime<Utc>) -> Result<(), PortError>;

    /// Deletes what is released by now and returns how many.
    fn clean_up(&self, now: DateTime<Utc>) -> Result<usize, PortError>;

    /// Copies whose server version vanishes before a date.
    fn vanishing_before(&self, date: DateTime<Utc>) -> Result<Vec<MessageKey>, PortError>;
}
