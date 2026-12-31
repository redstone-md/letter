use std::time::Duration;

use futures::{StreamExt, channel::mpsc};
use gpui::{Context, Task};
use letter_updates::{CompleteFile, UpdateError, Version};
use tokio::task::JoinHandle;

use super::Placing;
use crate::session::Session;

/// So often the line counts what has arrived.
pub(super) const COUNTING: Duration = Duration::from_millis(200);

/// Dropping it stops the download and leaves nothing of it.
pub struct Download {
    pub version: Version,
    pub received: u64,
    worker: JoinHandle<()>,
    _counting: Task<()>,
}

impl Drop for Download {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

enum Arrival {
    Bytes(u64),
    End(Result<CompleteFile, UpdateError>),
}

impl Session {
    /// "Update": brings the file. What comes then is another button, because
    /// the user has gone on writing meanwhile.
    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        let (Some(updater), Some(offer)) = (&self.services.updates, &self.updates.offer) else {
            return;
        };
        if self.updates.download.is_some() {
            return;
        }
        let version = offer.version().clone();
        let (updates, offer) = (updater.updates.clone(), offer.clone());
        let (tell, mut arrivals) = mpsc::unbounded();
        let worker = self.services.runtime.spawn(async move {
            let counted = tell.clone();
            let file = updates.fetch(&offer, move |bytes| {
                // Nobody counts for a window that is gone.
                let _closed = counted.unbounded_send(Arrival::Bytes(bytes));
            });
            let _closed = tell.unbounded_send(Arrival::End(file.await));
        });
        let counting = cx.spawn(async move |this, cx| {
            while let Some(arrival) = arrivals.next().await {
                let mut last = arrival;
                while let (Arrival::Bytes(_), Ok(next)) = (&last, arrivals.try_recv()) {
                    last = next;
                }
                let is_there = this.update(cx, |session, cx| {
                    session.follow_download(last);
                    cx.notify();
                });
                if is_there.is_err() {
                    return;
                }
                cx.background_executor().timer(COUNTING).await;
            }
        });
        let state = &mut self.updates;
        (state.fault, state.quiet_until) = (None, None);
        state.placing = Placing::default();
        state.download = Some(Download {
            version,
            received: 0,
            worker,
            _counting: counting,
        });
        cx.notify();
    }

    fn follow_download(&mut self, arrival: Arrival) {
        let state = &mut self.updates;
        match arrival {
            Arrival::Bytes(received) => {
                if let Some(download) = &mut state.download {
                    download.received = received;
                }
            }
            Arrival::End(file) => {
                state.download = None;
                match file {
                    Ok(file) => state.ready = Some(file),
                    Err(error) => {
                        tracing::warn!(%error, "the new version was not downloaded");
                        state.fault = Some(error);
                    }
                }
            }
        }
    }

    pub fn stop_download(&mut self, cx: &mut Context<Self>) {
        self.updates.download = None;
        cx.notify();
    }
}
