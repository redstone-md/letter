//! Newer versions of Letter: asked for only after a yes, and only downloaded.

use std::time::Duration;

use chrono::{DateTime, Utc};
use futures::{StreamExt, channel::mpsc};
use gpui::{Context, Task};
use letter_updates::{Answer, CompleteFile, Offer, SourceError, UpdateError};
use rust_i18n::t;
use tokio::task::JoinHandle;

use super::Session;

/// So often the page counts what has arrived.
const COUNTING: Duration = Duration::from_millis(200);

/// `Session::updates`. All of it is empty while the program has no address or
/// no key.
#[derive(Default)]
pub struct UpdateState {
    pub offer: Option<Offer>,
    /// The file of `offer`, complete and checked.
    pub ready: Option<CompleteFile>,
    pub is_asking: bool,
    /// How the last question of this run ended.
    pub answered: Option<DateTime<Utc>>,
    pub fault: Option<UpdateError>,
    pub download: Option<Download>,
    /// No other question stood where the one about updates would.
    has_quiet_start: bool,
    /// Not before that moment does the daily question go out.
    next: Option<DateTime<Utc>>,
}

/// Dropping it stops the download and leaves nothing of it.
pub struct Download {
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
    /// The host that would be asked. `None` when nothing speaks of updates.
    pub fn update_host(&self) -> Option<&str> {
        let updater = self.services.updates.as_ref();
        updater.map(|updater| updater.address.host())
    }

    /// Whether the user has to say first if anybody may be asked.
    pub fn wants_word_on_updates(&self) -> bool {
        // The first start asks enough already, and nobody shall agree here with
        // a second click on the question before.
        self.attention.closed_since.is_some()
            && self.updates.has_quiet_start
            && self.update_host().is_some()
            && self.settings.updates.daily.is_none()
    }

    /// What an earlier start found out. It asks nobody.
    pub(super) fn prepare_updates(&mut self, cx: &mut Context<Self>) {
        self.updates.has_quiet_start = self.settings.notifications.keep_watching.is_some();
        let Some(updater) = &self.services.updates else {
            return;
        };
        let updates = updater.updates.clone();
        let look = async move {
            updates.tidy().await?;
            anyhow::Ok((updates.known(), updates.ready().await?))
        };
        self.run(look, cx, |session, found, _| {
            if let Some((offer, ready)) = found {
                (session.updates.offer, session.updates.ready) = (offer, ready);
            }
        });
    }

    pub fn set_daily_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.updates.daily = Some(on));
        if on {
            self.look_for_update(cx);
        }
    }

    /// Once a day, and only when the user agreed. The engine counts the time.
    pub(super) fn look_for_update(&mut self, cx: &mut Context<Self>) {
        let consent = self.settings.updates.daily;
        let is_early = self.updates.next.is_some_and(|next| Utc::now() < next);
        let Some(updater) = self.services.updates.as_ref() else {
            return;
        };
        if consent != Some(true) || is_early || self.updates.is_asking {
            return;
        }
        let updates = updater.updates.clone();
        let asking = self.services.runtime.spawn(async move {
            let answer = updates.ask_daily(consent).await;
            (answer, updates.next_question().ok())
        });
        self.updates.is_asking = true;
        cx.spawn(async move |this, cx| {
            let told = asking.await;
            this.update(cx, |session, cx| {
                session.updates.is_asking = false;
                let Ok((answer, next)) = told else { return };
                // Without a time to wait for, every minute would ask the disk.
                session.updates.next = next.or(Some(Utc::now() + chrono::TimeDelta::hours(1)));
                match answer {
                    Ok(None) => {}
                    Ok(Some(answer)) => {
                        // The same one is told once, not every day.
                        if let Answer::Newer(offer) = &answer
                            && session.updates.offer.as_ref() != Some(&**offer)
                        {
                            let version = offer.version();
                            session.inform(t!("updates.found", version = version), cx);
                        }
                        session.note_answer(Ok(answer));
                    }
                    // A computer without a network is no news.
                    Err(UpdateError::Source(SourceError::Unreachable(reason))) => {
                        tracing::debug!(%reason, "nobody answers about updates");
                    }
                    Err(error) => session.note_answer(Err(error)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "Check now".
    pub fn check_for_update(&mut self, cx: &mut Context<Self>) {
        let Some(updater) = self.services.updates.as_ref() else {
            return;
        };
        if self.updates.is_asking {
            return;
        }
        let updates = updater.updates.clone();
        let asking = self
            .services
            .runtime
            .spawn(async move { updates.ask_now().await });
        (self.updates.is_asking, self.updates.fault) = (true, None);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = asking.await;
            this.update(cx, |session, cx| {
                session.updates.is_asking = false;
                if let Ok(answer) = answer {
                    session.note_answer(answer);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn note_answer(&mut self, answer: Result<Answer, UpdateError>) {
        let state = &mut self.updates;
        match answer {
            Ok(answer) => {
                (state.answered, state.fault) = (Some(Utc::now()), None);
                let offer = match answer {
                    Answer::UpToDate => None,
                    Answer::Newer(offer) => Some(*offer),
                };
                if offer != state.offer {
                    (state.ready, state.download) = (None, None);
                }
                state.offer = offer;
            }
            Err(error) => {
                tracing::warn!(%error, "no use of what was said about updates");
                state.fault = Some(error);
            }
        }
    }

    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        let (Some(updater), Some(offer)) = (&self.services.updates, &self.updates.offer) else {
            return;
        };
        if self.updates.download.is_some() {
            return;
        }
        let (updates, offer) = (updater.updates.clone(), offer.clone());
        let (tell, mut arrivals) = mpsc::unbounded();
        let worker = self.services.runtime.spawn(async move {
            let counted = tell.clone();
            let file = updates.fetch(&offer, move |bytes| {
                // Nobody counts for a page that is gone.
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
        self.updates.fault = None;
        self.updates.download = Some(Download {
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
