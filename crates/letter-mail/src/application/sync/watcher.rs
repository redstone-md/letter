//! The connection that only waits for new mail.

use std::sync::Arc;

use chrono::Utc;

use super::{
    clock::{after, rest_until},
    connections::Connections,
    faults::is_login,
    schedule::Pace,
    signals::Signals,
};
use crate::{
    domain::{
        error::MailError,
        health::{Failure, FailureKind},
    },
    infrastructure::imap::{INBOX, Sight},
};

/// Reports changes of the inbox to the working connection. Its own failures
/// are no fault of the mailbox: the inbox is asked for more often then.
pub(super) struct Watcher {
    pub connections: Arc<Connections>,
    pub signals: Arc<Signals>,
    pub pace: Arc<Pace>,
}

impl Watcher {
    /// Returns when the inbox cannot or must not be watched separately.
    pub async fn run(&self) {
        let mut failures = 0;
        while !self.signals.is_single() {
            self.signals.online.notified().await;
            let Err(error) = self.watch(&mut failures).await else {
                break;
            };
            self.signals.set_watched(false);
            tracing::debug!(%error, "the inbox is no longer watched");
            if Failure::of(&error).kind == FailureKind::TooManyConnections {
                self.signals.go_single();
            } else if is_login(&error) {
                self.signals.doubt_login();
            }
            rest_until(after(Utc::now(), self.pace.retry(failures))).await;
            failures = failures.saturating_add(1);
        }
        self.signals.set_watched(false);
    }

    /// Ends without an error when this connection is of no use.
    async fn watch(&self, failures: &mut u32) -> Result<(), MailError> {
        let mut connection = self.connections.open().await?;
        if !connection.can_watch() {
            connection.close().await;
            return Ok(());
        }
        connection.enter(INBOX).await?;
        self.signals.set_watched(true);
        loop {
            let limit = after(Utc::now(), self.pace.patience.watch);
            let interrupt = async {
                tokio::select! {
                    () = self.signals.became_single() => {}
                    // The timers of a sleeping computer stand still.
                    _ = rest_until(limit) => {}
                }
            };
            let (watched, sight) = connection.watch(interrupt).await?;
            connection = watched;
            *failures = 0;
            if self.signals.is_single() {
                connection.close().await;
                return Ok(());
            }
            tracing::trace!(changed = sight == Sight::Changed, "the inbox was heard");
            self.signals.call_inbox();
        }
    }
}
