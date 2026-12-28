use letter_accounts::AccountId;
use letter_mail::{DraftNews, MailChange, MailError, Outgoing};

/// What came of it, for the interface.
#[derive(Debug)]
pub enum DispatchEvent {
    /// A round of changes ended; lists may differ from what was wished.
    Carried(Vec<Refusal>),
    /// A round of the outbox ended.
    Posted {
        unsent: Vec<Outgoing>,
        /// Letters that went out in it.
        sent: Vec<SentLetter>,
    },
    Drafts(Vec<DraftNews>),
    /// Something is wrong on this computer. Faults of servers are not told
    /// here: the mailbox reports them.
    Failed(MailError),
}

/// A letter that is out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentLetter {
    pub account: AccountId,
    /// See `NewOutgoing::follow_up`.
    pub follow_up: Option<String>,
}

/// A job that a server did not carry out for every message.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub change: MailChange,
    /// It should have taken an earlier job back.
    pub is_undo: bool,
    pub count: u32,
    pub total: u32,
    /// The words of the server.
    pub reason: Option<String>,
}
