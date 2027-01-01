use chrono::{DateTime, Utc};
use letter_core::{AccountId, MessageKey};
use serde::{Deserialize, Serialize};

use super::{
    deadline::{AnswerWay, Deadline, Quote},
    parties::{OwnObject, Party},
    reason::Reason,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CaseId(pub i64);

/// One obligation. It exists because somebody waits, and ends when it is
/// settled, not when a mail was opened or moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub id: CaseId,
    pub content: CaseDraft,
    pub state: CaseState,
    pub opened_at: DateTime<Utc>,
    pub closed: Option<(DateTime<Utc>, ClosedBy)>,
    /// The other side says that it is closed, but the rules did not agree.
    pub is_said_closed: bool,
    /// Every message in it, oldest first, over all accounts.
    pub messages: Vec<MessageKey>,
    /// The date of the last message.
    pub last_news_at: DateTime<Utc>,
}

impl CaseDraft {
    /// Whether a mail to the other side settles it. A stated loss, a date, a
    /// case number or a panel needs more than a mail.
    pub fn is_settled_by_mail(&self) -> bool {
        self.consequence.is_none()
            && self.case_number.is_none()
            && (self.due.is_none() || self.invitation.is_some())
            && self.answer_way != AnswerWay::Panel
    }
}

/// What a message says about a case that does not exist yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseDraft {
    pub party: Party,
    /// The visible name of the other side.
    pub who: String,
    /// The cleaned subject, or what the user made of it.
    pub title: String,
    /// The account that will answer; the case may hold mail of others.
    pub account: AccountId,
    pub due: Option<Deadline>,
    /// Shown counting down only for a proven sender with a relation, or after
    /// the user confirmed the date.
    pub has_countdown: bool,
    pub consequence: Option<Quote>,
    pub answer_way: AnswerWay,
    pub case_number: Option<String>,
    /// What its reminders are about, equal for all of them. Never shown.
    pub matter: Option<String>,
    pub objects: Vec<OwnObject>,
    /// The strongest one is shown in the row.
    pub reasons: Vec<Reason>,
    /// The UID of the invitation the case stands for.
    pub invitation: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseState {
    NeedsMe,
    /// `Returns` knows until when.
    Later,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosedBy {
    You,
    /// Shown dimmed on Now until midnight.
    Them,
    /// The appointment began or was cancelled.
    Invitation,
}

/// What a message does to the cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseChange {
    /// The message has nothing to do with a case.
    None,
    Open(Box<CaseDraft>),
    /// The message joins a case.
    Update {
        case: CaseId,
        update: Box<CaseUpdate>,
    },
}

/// What a further message changes in a case. An empty field changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaseUpdate {
    /// Brings a done or put-away case back to Needs me.
    pub reopen: bool,
    pub close: Option<ClosedBy>,
    pub is_said_closed: bool,
    /// A newer reminder has a better one. What the user wrote stays.
    pub title: Option<String>,
    pub due: Option<Deadline>,
    /// `due` counts although a newer message named a later date.
    pub is_nearer: bool,
    pub consequence: Option<Quote>,
    pub case_number: Option<String>,
    pub objects: Vec<OwnObject>,
    pub reasons: Vec<Reason>,
}
