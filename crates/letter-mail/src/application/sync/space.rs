//! Asks from time to time how full the mailbox is.

use chrono::{DateTime, TimeDelta, Utc};

use super::{shift::Shift, worker::Worker};
use crate::{
    domain::{
        error::MailError,
        space::{MailboxSpace, Usage},
    },
    infrastructure::imap::ImapConnection,
};

const INTERVAL: TimeDelta = TimeDelta::hours(1);

/// Mailboxes that take only so many messages and do not say so.
const KNOWN_LIMITS: [(&str, u64); 1] = [("imap.seznam.cz", 120_000)];

impl Worker {
    /// Asks along with other work, so that no connection is opened for it.
    pub(super) async fn measure_space(&self, shift: &mut Shift, now: DateTime<Utc>) {
        if shift.measured_at.is_some_and(|last| now < last + INTERVAL) {
            return;
        }
        let Some(connection) = shift.connection.as_mut() else {
            return;
        };
        match self.space(connection).await {
            Ok(space) => {
                shift.measured_at = Some(now);
                self.book.save_space(space).await;
            }
            Err(error) => {
                tracing::warn!(%error, "the fill level of a mailbox was not read");
                shift.connection = None;
            }
        }
    }

    async fn space(&self, connection: &mut ImapConnection) -> Result<MailboxSpace, MailError> {
        let mut space = connection.space().await?;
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
