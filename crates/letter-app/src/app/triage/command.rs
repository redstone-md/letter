//! What the user can do with a case or a mail, and how it is taken back.

use chrono::{DateTime, Utc};
use letter_attention::{DecisionId, MessageKey, NewReturn, ReturnItem, Target};
use letter_mail::{FolderRole, MessageId};
use letter_spam::Verdict;
use letter_work::CaseSnapshot;

/// Until when something is put away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wait {
    pub until: DateTime<Utc>,
    /// An answer brings it back earlier.
    pub until_answer: bool,
    /// Shown again when it returns; may be empty.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the pages of package 1.10a send the other ones")
)]
pub enum Command {
    /// The case is closed, or the mail is settled. Nothing moves on the server.
    Done,
    Later(Wait),
    /// Makes a case of a mail, or brings a case back.
    NeedsMe,
    /// The text of this mail makes no case any more.
    NotACase,
    /// Mail like this, or everything from this person, never asks again and is
    /// never kept quiet.
    StayVisible,
    Spam,
    NotSpam,
    /// Corrects or confirms the date of a case, or sets the first one.
    ChangeDate(DateTime<Utc>),
}

/// What a command did. The bar names it, and undo needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Receipt {
    pub command: Command,
    pub item: ReturnItem,
    /// The message that stood for the item.
    pub message: Option<MessageKey>,
    /// Everything that was decided about, the widest last.
    pub reach: Vec<Target>,
    /// How many mails the widest target reaches so far.
    pub alike: usize,
    /// Moves that the server still has to make.
    pub moves: Vec<Move>,
    pub(super) before: Before,
}

/// A mail that goes to another folder of its account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub message: MessageId,
    pub from: FolderRole,
    pub to: FolderRole,
}

impl Move {
    pub fn back(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            ..self
        }
    }
}

/// How things stood, for undo.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Before {
    pub decisions: Vec<DecisionId>,
    pub cases: Vec<CaseSnapshot>,
    pub wait: Option<NewReturn>,
    /// Messages whose place may change.
    pub messages: Vec<MessageKey>,
    pub lesson: Option<(MessageId, Verdict)>,
}
