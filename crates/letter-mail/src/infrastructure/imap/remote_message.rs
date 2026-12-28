use chrono::{DateTime, Utc};

use crate::domain::message::{MessageState, ReadStage};

/// A message as the server handed it over, whole or in part.
#[derive(Debug, Clone)]
pub(crate) struct RemoteMessage {
    pub uid: u32,
    /// `X-GM-MSGID`, on servers that announce `X-GM-EXT-1`.
    pub gmail_id: Option<u64>,
    pub seen: bool,
    pub flagged: bool,
    /// `None` when the server did not say. The current time never stands in.
    pub internal_date: Option<DateTime<Utc>>,
    /// What `raw` holds. The parser marks the rest as not read.
    pub stage: ReadStage,
    /// Always a readable message:
    /// - `Headers`: the header block;
    /// - `Excerpt`: the header block without its `Content-…` lines, then the
    ///   MIME header of the first text part, a blank line and whole lines from
    ///   the beginning, and perhaps the end, of that part as it is encoded;
    /// - `Cut`: the first bytes of the message;
    /// - `Complete`: all of it.
    pub raw: Vec<u8>,
}

impl RemoteMessage {
    pub fn state(&self) -> MessageState {
        MessageState {
            uid: Some(self.uid),
            gmail_id: self.gmail_id,
            seen: self.seen,
            flagged: self.flagged,
            stage: self.stage,
        }
    }
}
