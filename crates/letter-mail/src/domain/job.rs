use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::MessageKey;
use serde::{Deserialize, Serialize};

use super::folder::FolderRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepId(pub i64);

/// One thing the user or somebody else did to any number of messages on the
/// servers. It is written down before the first command goes out, so that it
/// goes on after a lost connection or a restart and can be undone exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJob {
    pub origin: JobOrigin,
    pub change: MailChange,
    /// Why, for the journal, when it was not the user.
    pub reason: String,
    /// The job that this one takes back. `change` is then the change that is
    /// undone, and the steps restore each message to its own earlier state.
    pub undo_of: Option<JobId>,
    /// A small act of the user goes before the rest of a large job.
    pub is_urgent: bool,
    /// Nothing goes out before this moment, so that an accidental key can be
    /// taken back.
    pub hold_until: Option<DateTime<Utc>>,
    pub steps: Vec<NewStep>,
}

/// Who began a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobOrigin {
    You,
    Letter,
    Filter,
    Module,
    Program,
}

/// What happens to every message of a job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailChange {
    Seen(bool),
    Flagged(bool),
    /// Into the folder with this role. On Gmail, the archive means that the
    /// label of the inbox is taken off.
    Move(FolderRole),
    /// Into a folder by its name on the server.
    MoveTo(String),
    /// For ever. It cannot be undone, and only the user can begin it.
    Delete,
}

impl StepAction {
    /// Gmail's name for the label of the inbox.
    pub(crate) const INBOX_LABEL: &'static str = "\\Inbox";
}

impl StepItem {
    pub fn is_waiting(&self) -> bool {
        self.outcome == ItemOutcome::Waiting
    }

    pub(crate) fn was(&self, flag: Flag) -> bool {
        match flag {
            Flag::Seen => self.was_seen,
            Flag::Flagged => self.was_flagged,
        }
    }
}

/// One command for the server: an account, a folder and at most
/// `NewStep::LARGEST` messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStep {
    pub account: AccountId,
    /// The name of the folder as the server spells it.
    pub folder: String,
    /// The numbering that `StepItem::uid` belongs to.
    pub uid_validity: u32,
    pub action: StepAction,
    pub items: Vec<StepItem>,
}

impl NewStep {
    pub const LARGEST: usize = 500;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepAction {
    Mark {
        flag: Flag,
        on: bool,
    },
    /// Into a folder by its name on the server.
    Move {
        to: String,
    },
    /// Gmail only: puts a label on or takes it off.
    Label {
        name: String,
        on: bool,
    },
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flag {
    Seen,
    Flagged,
}

/// A message in a step, with its state before, which is what undo restores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepItem {
    pub key: MessageKey,
    /// `None` for a message that was just moved here and has no number yet; it
    /// is found by its Message-ID.
    pub uid: Option<u32>,
    pub was_seen: bool,
    pub was_flagged: bool,
    /// Gmail only, where the trash and spam take all labels off: those that
    /// the message has outside of them, so that they come back with it.
    pub labels_before: Vec<String>,
    /// Its number in the target folder, as `COPYUID` gave it.
    pub uid_after: Option<u32>,
    pub outcome: ItemOutcome,
    /// Noted before a move of a message that has no Message-ID to be found by.
    pub build: Option<Build>,
}

/// What stays the same when a message is moved or copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Build {
    pub size: u32,
    pub internal_date: Option<DateTime<Utc>>,
}

/// What is written down right before the first command of a step that changes
/// something goes out. A later try reads from it how far this one can have got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Departure {
    /// Every message that the step brings to its target gets this number there
    /// or a higher one.
    pub target_next: Option<u32>,
    /// For items without a Message-ID, by their position in the step.
    pub builds: Vec<(usize, Build)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemOutcome {
    #[default]
    Waiting,
    Done,
    /// It was in the wanted state before; undo leaves it alone.
    Unchanged,
    Refused,
    /// Another device changed it meanwhile, and the newer change wins.
    ChangedElsewhere,
    /// The server does not have it any more.
    Gone,
    /// Several messages, or none, fit; so none was touched.
    Ambiguous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    /// Written down, but not to go out: the change was not made here yet, or
    /// the log is an old copy and nobody knows what happened since.
    Prepared,
    Waiting,
    /// The command may have reached the server. After a crash the mailbox is
    /// looked at before anything is sent again.
    Sent,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: StepId,
    pub job: JobId,
    pub content: NewStep,
    pub state: StepState,
    /// How often it was tried.
    pub attempts: u32,
    /// Whether a command of an earlier try may have changed something.
    pub went_out: bool,
    /// See `Departure::target_next`.
    pub target_next: Option<u32>,
    /// The numbering of the target folder that `uid_after` belongs to.
    pub uid_validity_after: Option<u32>,
    pub error: Option<String>,
}

impl Step {
    /// How long to wait before asking again for a step that is held up by one
    /// that is with a server.
    pub const MEANWHILE: TimeDelta = TimeDelta::seconds(2);
}

/// What came out of a step that was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepResult {
    /// `Done` or `Failed`.
    pub state: StepState,
    pub uid_validity_after: Option<u32>,
    pub error: Option<String>,
    /// For each item, in the order of the step: what happened and its number in
    /// the target folder.
    pub items: Vec<(ItemOutcome, Option<u32>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// Nothing went out yet, so it can be cancelled without a trace.
    Waiting,
    Running,
    /// Every step ended; `JobTally` says how well.
    Done,
    Cancelled,
}

/// A line of the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: JobId,
    pub at: DateTime<Utc>,
    pub origin: JobOrigin,
    pub change: MailChange,
    pub reason: String,
    pub undo_of: Option<JobId>,
    /// The job that took this one back.
    pub undone_by: Option<JobId>,
    pub state: JobState,
    /// The user stopped it for now.
    pub is_paused: bool,
    pub tally: JobTally,
}

/// "36,988 of 37,000, 12 refused". The numbers stay after the items are gone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JobTally {
    pub total: u32,
    /// `Done` and `Unchanged`.
    pub done: u32,
    pub refused: u32,
    /// `ChangedElsewhere` and `Gone`.
    pub elsewhere: u32,
    pub ambiguous: u32,
}
