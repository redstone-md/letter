use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, AccountId};
use letter_core::Address;
use serde::{Deserialize, Serialize};

use super::{send_plan::SendPlan, stored_draft::DraftId};

/// A message as it goes out: exactly these bytes to exactly these people. It is
/// encoded once, so a second attempt sends the same Message-ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingMail {
    /// Without angle brackets.
    pub rfc_id: String,
    pub subject: String,
    /// The address in the envelope, one of the user's own.
    pub sender: String,
    /// Everybody in the envelope, blind copies included.
    pub recipients: Vec<String>,
    /// They stand in no header of `raw`; only the local copy names them.
    pub blind_copies: Vec<Address>,
    pub raw: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OutgoingId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOutgoing {
    pub account: AccountId,
    pub mail: OutgoingMail,
    /// The draft it was made of. It is kept until the message is out, so that
    /// undo and a refusal bring it back.
    pub draft: Option<DraftId>,
    /// The end of the time in which sending can be undone.
    /// For a planned message, the moment of the plan or of the next attempt.
    pub send_after: DateTime<Utc>,
    /// The user wants it to go out at this moment and not at once.
    pub plan: Option<SendPlan>,
    /// What the program has to do once it is out, such as closing a case. JSON
    /// that only the program reads.
    pub follow_up: Option<String>,
    /// The case it answers, by its number. `follow_up` says what becomes of that
    /// case, so the copy of this message must not end it.
    pub answers_case: Option<i64>,
    /// The user knows that the message before may have arrived and sends this one
    /// in its place. The doubt stays with the draft.
    pub replaces_unclear: bool,
}

impl NewOutgoing {
    /// The longest undo time. What waits longer was planned for later.
    pub const LONGEST_UNDO: TimeDelta = TimeDelta::seconds(30);
    /// A message that is later than this does not go out without a question.
    pub const LATEST: TimeDelta = TimeDelta::hours(2);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutgoingState {
    /// Goes out at `send_after`.
    Held,
    /// Letter was closed during the undo time, or the message is much too late.
    /// The user is asked first.
    Asking,
    /// Taken by one process.
    Sending,
    Sent,
    /// The server may have it. It is never sent again by itself.
    Unclear,
    /// The server refused it. `result` says why.
    Failed,
}

/// How handing a message to the server ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendResult {
    /// The server has it. That does not mean that it was delivered.
    Accepted,
    /// Nothing went out, and a later attempt may work.
    NotNow { reason: String },
    /// Nothing went out: the key store of this computer is locked. It is tried
    /// again, and the user can unlock it.
    KeysLocked,
    /// Nothing went out, and nothing will without a change.
    Refused { what: Refused, reason: String },
    /// The connection ended after the text, before the answer.
    Unclear { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refused {
    /// The login.
    Password,
    /// "smtp.example refuses info@firm.example."
    Sender(String),
    Recipient(String),
    TooLarge,
    /// The account was removed before the message went out.
    Account,
    /// The text or something else.
    Message,
}

/// Whether the copy for the Sent folder exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filing {
    Waiting,
    Done,
    /// The provider makes the copy itself.
    ByProvider,
}

/// Who puts sent mail into the Sent folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SentCopies {
    /// The provider. After an unclear result its folder can be asked.
    ByProvider,
    /// The provider, perhaps under another Message-ID: a copy made here could
    /// not be matched with its own.
    ByProviderRenamed,
    /// Letter. An unclear result stays unclear: "This provider keeps no record
    /// we can check."
    ByLetter,
}

impl SentCopies {
    pub fn of(account: &Account) -> Self {
        match account.smtp.host.to_lowercase().as_str() {
            "smtp.gmail.com" | "smtp.googlemail.com" => Self::ByProvider,
            "smtp-mail.outlook.com" | "smtp.office365.com" => Self::ByProviderRenamed,
            _ => Self::ByLetter,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub id: OutgoingId,
    pub content: NewOutgoing,
    pub state: OutgoingState,
    pub added_at: DateTime<Utc>,
    /// When the server took it, refused it or left it unclear.
    pub ended_at: Option<DateTime<Utc>>,
    pub attempts: u32,
    /// Of the last attempt.
    pub result: Option<SendResult>,
    pub filing: Filing,
}
