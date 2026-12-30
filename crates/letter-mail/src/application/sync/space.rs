//! Asks from time to time how full the mailbox is.

use chrono::{DateTime, TimeDelta, Utc};

use super::{faults::is_unreadable, shift::Shift, worker::Worker};
use crate::domain::{
    error::MailError,
    space::{MailboxSpace, Usage},
};

const INTERVAL: TimeDelta = TimeDelta::hours(1);

/// Mailboxes that take only so many messages and do not say so.
const KNOWN_LIMITS: [(&str, u64); 1] = [("imap.seznam.cz", 120_000)];

impl Worker {
    /// Asks along with other work, so that no connection is opened for it. Also
    /// a server that fails is asked only once in an hour.
    pub(super) async fn measure_space(&self, shift: &mut Shift, now: DateTime<Utc>) {
        if shift.measured_at.is_some_and(|last| now < last + INTERVAL) {
            return;
        }
        let Some(connection) = shift.connection.as_mut() else {
            return;
        };
        shift.measured_at = Some(now);
        let measured = match connection.space().await {
            Ok(space) => Ok(space),
            Err(error) => {
                tracing::warn!(%error, "the fill level of a mailbox was not read");
                shift.connection = None;
                // The same question would end the same way. What was known before
                // is no longer true either.
                match is_unreadable(&error) {
                    true => Ok(MailboxSpace::unknown(now)),
                    false => Err(error),
                }
            }
        };
        match measured.and_then(|space| self.with_known_limits(space)) {
            Ok(space) => self.book.save_space(space).await,
            Err(error) => tracing::warn!(%error, "the last fill level of a mailbox stays"),
        }
    }

    fn with_known_limits(&self, mut space: MailboxSpace) -> Result<MailboxSpace, MailError> {
        let account = &self.connections.account;
        let known = KNOWN_LIMITS
            .iter()
            .find(|(host, _)| account.imap.host.eq_ignore_ascii_case(host));
        if let (None, Some((_, limit))) = (space.messages, known) {
            let folders = self.store.coverage(&account.id)?;
            space.messages = Some(Usage {
                used: folders.iter().map(|folder| folder.remote.total).sum(),
                limit: *limit,
            });
        }
        Ok(space)
    }
}
