//! Leaving a newsletter: which ways its headers offer, and what became of it.

pub mod offers;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{AccountId, BulkMarks, MessageContent, MessageKey, PortError};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use super::{error::MailError, outgoing::OutgoingId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnsubscribeId(pub i64);

/// One newsletter in one mailbox: its `List-Id`, or its address when it names
/// none.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Newsletter {
    pub account: AccountId,
    /// `list:<news.shop.example>` or `from:news@shop.example`, lowercase.
    pub name: String,
}

impl Newsletter {
    /// `None` for a message without a sender.
    pub fn of(account: &AccountId, content: &MessageContent) -> Option<Self> {
        let list = content.bulk.list_id.as_deref();
        let name = match list.map(str::trim).filter(|list| !list.is_empty()) {
            // A name in front of the brackets changes from issue to issue.
            Some(list) => {
                let start = list.rfind('<').unwrap_or_default();
                format!("list:{}", list[start..].to_lowercase())
            }
            None => format!("from:{}", content.from.first()?.email.to_lowercase()),
        };
        Some(Self {
            account: account.clone(),
            name,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUnsubscribe {
    pub newsletter: Newsletter,
    /// The address that writes it, lowercase.
    pub sender: String,
    /// The mail whose button was pressed.
    pub message: MessageKey,
    /// Its headers for leaving, for the time when the mail is gone.
    pub marks: BulkMarks,
    /// The end of the time in which it can be taken back.
    pub send_after: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnsubscribeState {
    /// Goes on at `send_after`.
    Held,
    /// Letter was closed during the undo time. The user is asked first.
    Asking,
    /// The request is on its way.
    Working,
    /// `result` says how. Nothing is tried again.
    Ended,
}

/// What became of the wish.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnsubscribeResult {
    /// The one-click request was taken.
    Requested,
    /// A letter to the list is in the outbox under this number.
    Written(i64),
    /// Only the user can finish it, on this page. Letter does not open it.
    Page(Url),
    /// The headers name no way that Letter takes.
    NoWay,
    /// Nothing went out yet; a later attempt may work.
    NotNow { reason: String },
    /// The server of the newsletter said no. There is no second request.
    Refused { reason: String },
    /// The request may have arrived. There is no second one.
    Unclear { reason: String },
}

impl UnsubscribeResult {
    pub fn letter(&self) -> Option<OutgoingId> {
        match self {
            Self::Written(id) => Some(OutgoingId(*id)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsubscribe {
    pub id: UnsubscribeId,
    pub content: NewUnsubscribe,
    pub state: UnsubscribeState,
    pub added_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub attempts: u32,
    /// Of the last attempt.
    pub result: Option<UnsubscribeResult>,
    /// When a mail came although the time for it was over.
    pub wrote_again_at: Option<DateTime<Utc>>,
}

impl Unsubscribe {
    /// So long a newsletter may still write, as laws and lists usually have it.
    pub const GRACE: TimeDelta = TimeDelta::days(10);
    /// After that nobody looks any more whether it still writes.
    pub const WATCHED: TimeDelta = TimeDelta::days(100);

    /// "Still writes. It stays quiet here."
    pub fn still_writes(&self) -> bool {
        self.wrote_again_at.is_some()
            || matches!(self.result, Some(UnsubscribeResult::Refused { .. }))
    }
}

/// Why a wish was not taken.
#[derive(Debug, Error)]
pub enum UnsubscribeError {
    /// An answer to spam tells its sender that somebody reads here.
    #[error("the sender of this newsletter is not proven")]
    Unproven,
    #[error("this mail names no way to leave the newsletter")]
    NoWay,
    #[error(transparent)]
    Mail(#[from] MailError),
}

impl From<PortError> for UnsubscribeError {
    fn from(error: PortError) -> Self {
        Self::Mail(error.into())
    }
}
