//! What the working connection does between two rounds, when the server allows
//! no other: a little of everything in turn.

use chrono::{DateTime, Utc};

use super::{
    clock::{Rested, rest_until},
    faults::is_local,
    history::Advance,
    shift::Shift,
    worker::Worker,
};
use crate::infrastructure::imap::{INBOX, Sight};

impl Worker {
    /// Waits for the next reason to read something.
    pub(super) async fn rest(&self, shift: &mut Shift) {
        let names = shift.folders.iter().map(|f| f.remote_name.as_str());
        let next = shift.schedule.next(names, Utc::now());
        let next = shift.not_before.map_or(next, |moment| moment.max(next));
        if shift.is_parked {
            self.signals.wake.woken().await;
            return shift.start_over();
        }
        if self.signals.is_single()
            && shift.not_before.is_none()
            && self.take_turns(shift, next).await
        {
            return;
        }
        tokio::select! {
            () = self.signals.wake.woken() => shift.start_over(),
            () = self.signals.inbox_called() => {}
            rested = rest_until(next) => if rested == Rested::Slept {
                shift.connection = None;
                shift.start_over();
            }
        }
    }

    /// With a single connection: reads a batch of history, or watches the
    /// inbox. Returns `false` when neither is possible.
    async fn take_turns(&self, shift: &mut Shift, next: DateTime<Utc>) -> bool {
        let Some(mut connection) = shift.connection.take() else {
            return false;
        };
        let mut history = self.history.lock().await;
        if history.has_work().unwrap_or_default() {
            let advanced = history.advance(&mut connection).await;
            self.book.add_traffic(connection.take_traffic()).await;
            match advanced {
                Ok(Advance::More { .. }) => {
                    shift.connection = Some(connection);
                    return true;
                }
                Ok(Advance::Paused | Advance::Done) => {}
                Err(error) => {
                    tracing::debug!(%error, "history was interrupted");
                    self.store.heed(&error);
                    if history.careful.take_hurry() {
                        // A round opens the next connection when it finds
                        // something to do.
                        shift.schedule.call(INBOX);
                        return true;
                    }
                    if !is_local(&error) {
                        return false;
                    }
                }
            }
        }
        drop(history);
        if !connection.can_watch() {
            shift.connection = Some(connection);
            return false;
        }
        if !connection.is_in(INBOX) {
            if let Err(error) = connection.enter(INBOX).await {
                tracing::debug!(%error, "the inbox cannot be watched");
                return false;
            }
            // What came since the last look is not reported any more.
            shift.schedule.call(INBOX);
            shift.connection = Some(connection);
            return true;
        }
        let mut is_woken = false;
        let interrupt = async {
            tokio::select! {
                () = self.signals.wake.woken() => is_woken = true,
                _ = rest_until(next) => {}
            }
        };
        match connection.watch(interrupt).await {
            Ok((connection, sight)) => {
                shift.connection = Some(connection);
                if sight == Sight::Changed {
                    shift.schedule.call(INBOX);
                }
            }
            Err(error) => tracing::debug!(%error, "the watch has ended"),
        }
        if is_woken {
            shift.start_over();
        }
        true
    }
}
