//! What happens once a letter is out: its case is done, or something comes back
//! when nobody answers. It is written down with the letter and carried out when
//! that is out.

use chrono::{DateTime, Utc};
use gpui::Context;
use letter_attention::{CaseDraft, CaseId, MessageKey, ReturnItem};

use crate::{
    app::{
        dispatch::SentLetter,
        triage::{Command, Wait},
    },
    session::{Session, attention::PATIENCE},
    shared::calendar::in_working_days,
};

/// What the user chooses between (sections 5.4 and 14.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSending {
    Close,
    /// Away until they answer, and back at a date at the latest.
    Wait,
    /// The case stays on Now; without a case nothing happens.
    Keep,
}

impl AfterSending {
    /// The usual end of a case. One with a date or a loss is never put away by
    /// an answer alone.
    pub fn usual(case: &CaseDraft) -> Self {
        if case.is_settled_by_mail() {
            Self::Close
        } else {
            Self::Keep
        }
    }
}

/// What waits for the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waiting {
    Case(CaseId),
    /// The mail that was answered.
    Mail(MessageKey),
    /// The letter itself, which has no name before it is sent.
    Letter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowUp {
    Close(CaseId),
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
            Self::Close(case) => format!("close:{}", case.0),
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
            "close" => return Some(Self::Close(case(rest)?)),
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
            Self::Close(case)
            | Self::Keep(case)
            | Self::Wait {
                what: Waiting::Case(case),
                ..
            } => Some(*case),
            Self::Settle(_) | Self::Wait { .. } => None,
        }
    }
}

impl Session {
    /// Goes on with letters that went out before the board was read.
    pub(in crate::session) fn follow_up_early(&mut self, cx: &mut Context<Self>) {
        for sent in std::mem::take(&mut self.writing.unfollowed) {
            self.follow_up(&sent, cx);
        }
    }

    /// Does what the line above the letter said, now that it is out.
    pub(in crate::session) fn follow_up(&mut self, sent: &SentLetter, cx: &mut Context<Self>) {
        let Some(wish) = sent.follow_up.as_deref().and_then(FollowUp::read) else {
            return;
        };
        if !self.attention.is_read {
            // What is open is not known yet, right after the start.
            return self.writing.unfollowed.push(sent.clone());
        }
        // Somebody settled the case before the letter was out.
        let is_open = |id| self.open_case(&ReturnItem::Case(id)).is_some();
        if wish.case().is_some_and(|id| !is_open(id)) {
            return;
        }
        let (item, command) = match wish {
            FollowUp::Keep(_) => return,
            FollowUp::Close(case) => (ReturnItem::Case(case), Command::Done),
            FollowUp::Settle(key) => {
                let item = ReturnItem::Mail(key);
                if self.attention.unclear_entry(&item).is_none() {
                    return;
                }
                (item, Command::Done)
            }
            FollowUp::Wait { what, until } => {
                let item = match what {
                    Waiting::Case(case) => ReturnItem::Case(case),
                    Waiting::Mail(key) => ReturnItem::Mail(key),
                    Waiting::Letter => match &sent.key {
                        Some(key) => ReturnItem::Mail(key.clone()),
                        None => return,
                    },
                };
                // The date of a case may have come nearer meanwhile.
                let due = self.open_case(&item).and_then(|case| case.due.at());
                if due.is_some_and(|due| until >= due) {
                    return;
                }
                let wait = Wait {
                    until,
                    until_answer: true,
                    note: String::new(),
                };
                (item, Command::Later(wait))
            }
        };
        self.decide(item, command, cx);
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
        let wait = |what| FollowUp::Wait { what, until };
        for wish in [
            FollowUp::Close(CaseId(12)),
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
