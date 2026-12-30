use chrono::{DateTime, Utc};

/// How full a mailbox is, as its server said when it was last asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailboxSpace {
    pub measured_at: DateTime<Utc>,
    /// Bytes; `None` when the server names no limit.
    pub bytes: Option<Usage>,
    /// Some mailboxes take only so many messages, however small they are.
    pub messages: Option<Usage>,
}

impl MailboxSpace {
    /// The server names no limit, or says it in a way that cannot be read.
    pub(crate) fn unknown(measured_at: DateTime<Utc>) -> Self {
        Self {
            measured_at,
            bytes: None,
            messages: None,
        }
    }

    /// By whichever limit is nearer.
    pub fn level(&self) -> SpaceLevel {
        let usages = [self.bytes, self.messages].into_iter().flatten();
        usages
            .map(Usage::level)
            .max()
            .unwrap_or(SpaceLevel::Unknown)
    }
}

/// So much of a limit is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub used: u64,
    pub limit: u64,
}

impl Usage {
    /// Above 100 when the server lets a mailbox run over.
    pub fn percent(self) -> u64 {
        let percent = u128::from(self.used) * 100 / u128::from(self.limit.max(1));
        u64::try_from(percent).unwrap_or(u64::MAX)
    }

    fn level(self) -> SpaceLevel {
        match self.percent() {
            0..90 => SpaceLevel::Fine,
            90..97 => SpaceLevel::Warning,
            _ => SpaceLevel::NearlyFull,
        }
    }
}

/// What the fill level asks for, in rising order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SpaceLevel {
    /// The server gives no limit.
    Unknown,
    Fine,
    /// From 90 percent.
    Warning,
    /// From 97 percent: soon new mail is refused.
    NearlyFull,
}
