//! One group: what it is made of, and what tells it from the others.

use letter_attention::{MessageKey, Party, Stream, Target};
use letter_mail::MessageId;

use crate::app::groups::{Newsletter, NoticeGroup};

/// A group, whatever mail joins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GroupId {
    State(Stream),
    /// One without a state goes by its oldest mail.
    Repeated(Party, Option<MessageKey>),
    Newsletter(Target),
}

/// The group under the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Group {
    Notices(NoticeGroup),
    Newsletter(Newsletter),
}

impl Group {
    pub fn newest(&self) -> MessageId {
        match self {
            Self::Notices(group) => group.newest,
            Self::Newsletter(group) => group.newest,
        }
    }

    /// Whether it is this group, whatever joined it since.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Notices(one), Self::Notices(other)) => GroupId::of(one) == GroupId::of(other),
            (Self::Newsletter(one), Self::Newsletter(other)) => one.target == other.target,
            _ => false,
        }
    }

    /// The newest mail of each of its texts, the newest first.
    pub fn voices(&self) -> Vec<MessageId> {
        match self {
            Self::Notices(group) => {
                let mut voices = group.voices.clone();
                voices.sort_unstable_by(|one, other| other.cmp(one));
                voices
            }
            Self::Newsletter(group) => vec![group.newest],
        }
    }
}

impl GroupId {
    pub(super) fn of(group: &NoticeGroup) -> Self {
        match &group.stream {
            Some(stream) => Self::State(stream.clone()),
            None => Self::Repeated(group.party.clone(), group.mails.last().cloned()),
        }
    }
}
