//! What the user wants to happen once a letter is out, as it stands with the
//! letter in the outbox.

use chrono::{DateTime, Utc};
use letter_attention::{CaseId, MessageKey};

use crate::shared::calendar::in_working_days;

/// Working days after which an unanswered letter comes back.
pub const PATIENCE: u32 = 3;

/// What waits for the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waiting {
    Case(CaseId),
    /// The mail that was answered.
    Mail(MessageKey),
    /// The letter itself, which has no name before it is sent.
    Letter,
}

/// A case as it stood when the user wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// Mails that others wrote.
    pub mails: usize,
    /// No date, loss or number asked for more than an answer.
    pub is_settled_by_mail: bool,
}

impl Seen {
    /// Whether the case still asks for no more than the user knew.
    pub fn still_holds(self, now: Self) -> bool {
        now.mails <= self.mails && (now.is_settled_by_mail || !self.is_settled_by_mail)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowUp {
    /// The case is done, unless something joined it since the letter was
    /// written. `Dispatch::hand_over` notes how it stood.
    Close(CaseId, Option<Seen>),
    /// The mail that was answered leaves Unclear.
    Settle(MessageKey),
    /// Nothing happens to it; the outbox still knows whose answer this is.
    Keep(CaseId),
    Wait {
        what: Waiting,
        until: DateTime<Utc>,
    },
}

impl FollowUp {
    /// As it stands in the outbox.
    pub fn written(&self) -> String {
        match self {
            Self::Close(case, None) => format!("close:{}", case.0),
            Self::Close(case, Some(seen)) => {
                let Seen {
                    mails,
                    is_settled_by_mail,
                } = seen;
                format!("close:{}:{mails}:{is_settled_by_mail}", case.0)
            }
            Self::Keep(case) => format!("keep:{}", case.0),
            Self::Settle(key) => format!("settle:{key}"),
            Self::Wait { what, until } => {
                let until = until.timestamp();
                match what {
                    Waiting::Case(case) => format!("wait:{}:{until}", case.0),
                    Waiting::Letter => format!("wait-letter:{until}"),
                    // The key comes last, because it may hold any sign.
                    Waiting::Mail(key) => format!("wait-mail:{until}:{key}"),
                }
            }
        }
    }

    /// `None` for a wish of another program version. The case stays in sight.
    pub fn read(written: &str) -> Option<Self> {
        let (name, rest) = written.split_once(':')?;
        let moment = |text: &str| DateTime::from_timestamp(text.parse().ok()?, 0);
        let case = |text: &str| Some(CaseId(text.parse().ok()?));
        let (what, until) = match name {
            "close" => {
                let Some((id, seen)) = rest.split_once(':') else {
                    return Some(Self::Close(case(rest)?, None));
                };
                let (mails, is_settled_by_mail) = seen.split_once(':')?;
                let seen = Seen {
                    mails: mails.parse().ok()?,
                    is_settled_by_mail: is_settled_by_mail.parse().ok()?,
                };
                return Some(Self::Close(case(id)?, Some(seen)));
            }
            "keep" => return Some(Self::Keep(case(rest)?)),
            "settle" => return Some(Self::Settle(MessageKey::parse(rest)?)),
            "wait" => match rest.split_once(':') {
                Some((id, until)) => (Waiting::Case(case(id)?), moment(until)?),
                None => (Waiting::Case(case(rest)?), in_working_days(PATIENCE)),
            },
            "wait-letter" => (Waiting::Letter, moment(rest)?),
            "wait-mail" => {
                let (until, key) = rest.split_once(':')?;
                (Waiting::Mail(MessageKey::parse(key)?), moment(until)?)
            }
            _ => return None,
        };
        Some(Self::Wait { what, until })
    }

    /// The case that the letter answers.
    pub fn case(&self) -> Option<CaseId> {
        match self {
            Self::Close(case, _)
            | Self::Keep(case)
            | Self::Wait {
                what: Waiting::Case(case),
                ..
            } => Some(*case),
            Self::Settle(_) | Self::Wait { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use letter_accounts::AccountId;

    use super::*;

    #[test]
    fn a_wish_survives_the_outbox() {
        let until = DateTime::from_timestamp(1_800_000_000, 0).expect("a date");
        let key = MessageKey::gmail(AccountId::from_address("me:x@example.com"), 7);
        let seen = Seen {
            mails: 3,
            is_settled_by_mail: true,
        };
        let wait = |what| FollowUp::Wait { what, until };
        for wish in [
            FollowUp::Close(CaseId(12), None),
            FollowUp::Close(CaseId(12), Some(seen)),
            FollowUp::Keep(CaseId(12)),
            FollowUp::Settle(key.clone()),
            wait(Waiting::Case(CaseId(12))),
            wait(Waiting::Mail(key)),
            wait(Waiting::Letter),
        ] {
            assert_eq!(FollowUp::read(&wish.written()), Some(wish));
        }
        assert!(FollowUp::read("wait:12").is_some(), "from an older version");
        for strange in [
            "remind:12",
            "close",
            "wait-mail:x:y",
            "wait-letter:9999999999999999",
        ] {
            assert_eq!(FollowUp::read(strange), None);
        }
    }
}
