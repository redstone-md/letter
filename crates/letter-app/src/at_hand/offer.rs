use std::fmt;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{ContentMark, Facts, OneTimeCode, Standing, confirming_link, one_time_code};
use letter_core::MessageContent;
use letter_mail::{MailError, MailStore, MessageId};

/// Links that confirm an address seldom live longer, and nobody waits longer
/// for one.
const LINK_LIFE: TimeDelta = TimeDelta::hours(24);

/// What a mail offers as one button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtHand {
    Code(FreshCode),
    Confirm(ConfirmingLink),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshCode {
    pub code: OneTimeCode,
    pub until: DateTime<Utc>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmingLink {
    pub target: String,
    pub until: DateTime<Utc>,
}

/// Whoever has the link has the account.
impl fmt::Debug for ConfirmingLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfirmingLink")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl FreshCode {
    /// The code of a text that came at this moment.
    pub fn of(subject: &str, body: &str, came_at: DateTime<Utc>) -> Option<Self> {
        let code = one_time_code(&format!("{subject}\n{body}"))?;
        let until = came_at + code.life();
        Some(Self { code, until })
    }

    pub fn is_fresh(&self, now: DateTime<Utc>) -> bool {
        now < self.until
    }
}

impl AtHand {
    pub fn until(&self) -> DateTime<Utc> {
        match self {
            Self::Code(code) => code.until,
            Self::Confirm(link) => link.until,
        }
    }

    pub fn is_fresh(&self, now: DateTime<Utc>) -> bool {
        now < self.until()
    }

    /// Reads it from a mail, unless its time must be over. Not for the
    /// interface thread.
    pub fn read(
        store: &MailStore,
        id: MessageId,
        facts: &Facts,
    ) -> Result<Option<Self>, MailError> {
        let came_at = came_at(id);
        if facts.sender.standing != Standing::Proven || came_at + LINK_LIFE < Utc::now() {
            return Ok(None);
        }
        if facts.marks.contains(&ContentMark::Code) {
            let message = store.message(id)?;
            if let Some(code) = FreshCode::of(&message.subject, &message.body, came_at) {
                return Ok(Some(Self::Code(code)));
            }
        }
        Ok(Self::confirming(&store.content(id)?, facts, came_at))
    }

    fn confirming(content: &MessageContent, facts: &Facts, came_at: DateTime<Utc>) -> Option<Self> {
        let link = confirming_link(content, &facts.sender)?;
        Some(Self::Confirm(ConfirmingLink {
            target: link.target.clone(),
            until: came_at + LINK_LIFE,
        }))
    }
}

/// When a mail came, as its place in every list says it.
pub fn came_at(id: MessageId) -> DateTime<Utc> {
    id.listed_at().unwrap_or_default()
}
