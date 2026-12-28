//! Mail that comes again and again, put together: what one machine reports
//! about one thing, and each newsletter. It only reads.

mod newsletters;
mod notices;
mod standing;

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{MailStore, MessageId, MessageSummary};
use letter_work::WorkStore;

pub use newsletters::Newsletter;
pub use notices::{NoticeGroup, StreamState};
pub use standing::Standing;

use super::triage::{Desk, Fault, WINDOW};

/// Fewer mails are no group.
pub const ENOUGH: usize = 3;
const WEEK: TimeDelta = TimeDelta::days(7);

#[derive(Debug, Default)]
pub struct Groups {
    /// What needs attention first, then what comes most.
    pub notices: Vec<NoticeGroup>,
    /// What is opened least first.
    pub newsletters: Vec<Newsletter>,
    /// The agreement about all newsletters, when it was given.
    pub is_every_newsletter_quiet: Standing,
}

/// It blocks; run it away from the interface.
pub struct GroupReader {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    desk: Arc<Desk>,
}

impl GroupReader {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>, desk: Arc<Desk>) -> Self {
        Self { store, work, desk }
    }

    pub fn read(&self, now: DateTime<Utc>) -> Result<Groups, Fault> {
        let since = now - WINDOW;
        Ok(Groups {
            notices: self.notices(since, now)?,
            newsletters: self.newsletters(since)?,
            is_every_newsletter_quiet: self.every_newsletter()?,
        })
    }

    /// The rows of some mails, the newest first.
    pub fn rows(&self, ids: &[MessageId]) -> Result<Vec<MessageSummary>, Fault> {
        Ok(self.store.rows_of(ids)?)
    }

    fn row(&self, id: MessageId) -> Result<Option<MessageSummary>, Fault> {
        Ok(self.store.rows_of(&[id])?.into_iter().next())
    }
}
