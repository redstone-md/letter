use letter_accounts::AccountId;
use letter_core::MessageKey;
use letter_mail::{DraftNews, JobId, MailChange, MailError, Outgoing, OutgoingId, Unsubscribe};

/// Why the changes of an account do not go out now. They go on by themselves
/// when the cause is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halt {
    /// The network, or the server.
    NoAnswer,
    /// The password or the sign-in has to be given again.
    SignIn,
}

/// What came of it, for the interface.
#[derive(Debug)]
pub enum DispatchEvent {
    /// A round of changes ended; lists may differ from what was wished.
    Carried(Vec<Refusal>),
    /// A server answered one step of a job.
    Stepped(AccountId),
    /// `None` when nothing holds the account up any more.
    Halted(AccountId, Option<Halt>),
    /// A round of the outbox ended.
    Posted {
        unsent: Vec<Outgoing>,
        /// Letters that went out, and those whose follow-up is still open.
        sent: Vec<SentLetter>,
    },
    Drafts(Vec<DraftNews>),
    /// Every wish to leave a newsletter, the newest first.
    Newsletters(Vec<Unsubscribe>),
    /// Something is wrong on this computer. Faults of servers are not told
    /// here: the mailbox reports them.
    Failed(MailError),
}

/// A letter that is out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentLetter {
    pub id: OutgoingId,
    pub subject: String,
    pub account: AccountId,
    /// The name of its copy among the sent mail. `None` where the provider
    /// gives it another one.
    pub key: Option<MessageKey>,
    /// See `NewOutgoing::follow_up`.
    pub follow_up: Option<String>,
    /// The copy may still come, so it is worth waiting for `key`.
    pub is_copy_due: bool,
    /// Its draft was settled just now. Else only its follow-up is open.
    pub is_new: bool,
    /// Its draft is in an editor and stays there.
    pub is_open: bool,
}

/// A job that a server did not carry out for every message.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub job: JobId,
    pub change: MailChange,
    /// It should have taken an earlier job back.
    pub is_undo: bool,
    pub count: u32,
    /// Messages that this undo did not find any more.
    pub missed: u32,
    pub total: u32,
    /// The words of the server.
    pub reason: Option<String>,
}
