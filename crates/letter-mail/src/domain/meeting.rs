//! What became of a meeting that a message invites to.

use letter_core::{Address, Attendance, CalendarMethod, Standing};
use thiserror::Error;

use super::{error::MailError, message::MessageId};

/// A meeting as all the mail about it tells it, seen from one message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meeting {
    pub state: MeetingState,
    /// The last answer that went out from one of the user's addresses, unless
    /// the meeting was changed after it.
    pub own_answer: Option<Attendance>,
    /// The last answer of each guest. Only the organiser gets them.
    pub guests: Vec<(Address, Attendance)>,
    /// Other messages about single dates of this series, the newest first.
    pub single_dates: Vec<MessageId>,
    /// Who sent the asked message. Unless it is proven, what the message says
    /// is only a claim.
    pub standing: Standing,
    /// Messages in the organiser's name that would change this meeting but do
    /// not, because their sender is known less well than the one of the asked
    /// message; the newest first. They are shown as claims.
    pub claims: Vec<MessageId>,
    /// The earlier invitation that the asked message would change but does not,
    /// because its sender is known less well.
    pub disputes: Option<MessageId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetingState {
    /// The first and only version.
    Current,
    /// The newest version, in place of an earlier one.
    Changed { from: MessageId },
    /// There is a newer one.
    Replaced { by: MessageId },
    /// `by` is the message itself when it is the cancellation.
    Cancelled { by: MessageId },
}

/// One message about a meeting, or about one of its dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MeetingVersion {
    pub message: MessageId,
    pub method: CalendarMethod,
    pub occurrence: Option<String>,
    pub sequence: u32,
    /// Seconds since 1970.
    pub stamp: i64,
    pub organiser: String,
    /// Who sent the message, in lowercase.
    pub sender: String,
    /// The user sent it.
    pub is_own: bool,
    pub standing: Standing,
}

impl MeetingVersion {
    /// How the format orders versions.
    fn age(&self) -> (u32, i64) {
        (self.sequence, self.stamp)
    }

    /// Whether `other` speaks in the name of the one who may change this
    /// meeting. A stranger who knows the meeting is not enough.
    fn is_from_organiser(&self, other: &Self) -> bool {
        let is_organiser = other.sender == other.organiser || other.sender == self.sender;
        other.organiser == self.organiser && (is_organiser || other.is_own)
    }

    /// Whether `other` is what it says to be. Anybody can write the address of
    /// the organiser, so a change has to be proven as well as what it changes.
    fn believes(&self, other: &Self) -> bool {
        let needed = if self.is_own {
            Standing::Proven
        } else {
            self.standing
        };
        other.is_own
            || other.standing != Standing::Contradicted && other.standing.is_as_sure_as(needed)
    }

    /// Whether `other` is about this meeting or this date of it.
    fn concerns(&self, other: &Self) -> bool {
        // A cancelled series takes its single dates with it.
        let is_whole = other.occurrence.is_none();
        let is_cancelled = other.method == CalendarMethod::Cancel;
        let is_same = other.occurrence == self.occurrence;
        (is_same || (is_whole && is_cancelled)) && self.is_from_organiser(other)
    }

    /// Whether `other` is about a single date of this series.
    pub fn has_date(&self, other: &Self) -> bool {
        self.occurrence.is_none()
            && other.occurrence.is_some()
            && self.is_from_organiser(other)
            && self.believes(other)
    }

    /// What `Meeting::claims` names.
    pub fn claims<'a>(&self, others: &'a [Self]) -> impl Iterator<Item = &'a Self> {
        others.iter().filter(|other| {
            self.concerns(other) && other.age() > self.age() && !self.believes(other)
        })
    }

    /// What `Meeting::disputes` names. Anybody can send a meeting that he knows
    /// of once more, with another time.
    pub fn disputes<'a>(&self, others: &'a [Self]) -> Option<&'a Self> {
        let earlier = others.iter().filter(|other| {
            other.method == CalendarMethod::Request
                && other.occurrence == self.occurrence
                && other.age() < self.age()
                && !other.believes(self)
        });
        earlier.max_by_key(|other| other.age())
    }

    /// `others` are the invitations and cancellations of the same meeting.
    pub fn state(&self, others: &[Self]) -> MeetingState {
        if self.method == CalendarMethod::Cancel {
            return MeetingState::Cancelled { by: self.message };
        }
        let about_this = || {
            let others = others.iter();
            others.filter(|other| self.concerns(other) && self.believes(other))
        };
        let newer = about_this().filter(|other| other.age() > self.age());
        if let Some(last) = newer.max_by_key(|other| other.age()) {
            let by = last.message;
            return match last.method {
                CalendarMethod::Cancel => MeetingState::Cancelled { by },
                _ => MeetingState::Replaced { by },
            };
        }
        let older = about_this().filter(|other| {
            other.method == CalendarMethod::Request
                && other.sequence < self.sequence
                && other.believes(self)
        });
        match older.max_by_key(|other| other.age()) {
            Some(before) => MeetingState::Changed {
                from: before.message,
            },
            None => MeetingState::Current,
        }
    }

    /// Whether this answer is about `invitation` as it is now.
    pub fn answers(&self, invitation: &Self) -> bool {
        (self.is_own || self.standing != Standing::Contradicted)
            && self.method == CalendarMethod::Reply
            && self.occurrence == invitation.occurrence
            && self.sequence >= invitation.sequence
    }
}

/// An answer to an invitation, in the words of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetingAnswer {
    pub attendance: Attendance,
    pub subject: String,
    /// The text for organisers whose program does not understand the answer.
    pub text: String,
}

/// Why an invitation cannot be answered.
#[derive(Debug, Error)]
pub enum AnswerError {
    /// It has no part that asks for an answer.
    #[error("the message does not invite to a meeting")]
    NotAsked,
    #[error("the invitation does not say whom to answer")]
    NoOrganiser,
    #[error("the user organises this meeting")]
    IsOrganiser,
    #[error("the meeting is cancelled")]
    Cancelled { by: MessageId },
    #[error("there is a newer version of the invitation")]
    Replaced { by: MessageId },
    /// `Downloads::source` brings it.
    #[error("the source of the message is not here")]
    SourceMissing,
    #[error(transparent)]
    Mail(#[from] MailError),
}
