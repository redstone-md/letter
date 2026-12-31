//! Newer versions of Letter: found once a day, brought and put in place when the
//! user says so.

mod asking;
mod download;
mod installing;
mod news;
#[cfg(test)]
mod tests;

use chrono::{DateTime, TimeDelta, Utc};
use gpui::Context;
use letter_updates::{Arrived, CompleteFile, Known, Offer, UpdateError, Version};

pub use self::{
    download::Download,
    installing::{Obstacle, Placing},
    news::News,
};
use super::Session;

/// The start is busy enough, and the network may not be there yet.
const FIRST_LOOK: TimeDelta = TimeDelta::minutes(3);

/// `Session::updates`. All of it is empty in the demo.
#[derive(Default)]
pub struct UpdateState {
    pub offer: Option<Offer>,
    /// "Later": only the settings speak of the offer.
    pub is_put_off: bool,
    /// The file of `offer`, complete and checked.
    pub ready: Option<CompleteFile>,
    pub is_asking: bool,
    /// When GitHub answered last, also before this start.
    pub answered: Option<DateTime<Utc>>,
    /// Why "Check now" brought no answer.
    pub question_fault: Option<UpdateError>,
    /// Why the update did not go on.
    pub fault: Option<UpdateError>,
    pub download: Option<Download>,
    pub placing: Placing,
    /// This version took the place of an older one.
    pub arrived: Option<Arrived>,
    /// What the sheet "What is new" shows.
    pub news: News,
    /// A version that a notification may speak of.
    pub untold: Option<Version>,
    /// Not before that moment does the daily question go out.
    next: Option<DateTime<Utc>>,
}

impl UpdateState {
    /// What became of the last step belongs to its version. Notes may be edited
    /// after a release without asking the user again.
    fn take_offer(&mut self, offer: Option<Offer>) {
        if self.offer.as_ref().map(Offer::version) != offer.as_ref().map(Offer::version) {
            self.untold = offer.as_ref().map(|offer| offer.version().clone());
            (self.ready, self.download, self.fault) = (None, None, None);
            (self.placing, self.is_put_off) = (Placing::default(), false);
        }
        self.offer = offer;
    }
}

impl Session {
    /// The host that is asked. `None` when nothing speaks of updates.
    pub fn update_host(&self) -> Option<&str> {
        let updater = self.services.updates.as_ref();
        updater.map(|updater| updater.repository.host())
    }

    /// What an earlier start found out. It asks nobody.
    pub(super) fn prepare_updates(&mut self, cx: &mut Context<Self>) {
        self.updates.next = Some(Utc::now() + FIRST_LOOK);
        let Some(updater) = &self.services.updates else {
            return;
        };
        self.updates.arrived = updater.arrived.clone();
        let updates = updater.updates.clone();
        let look = async move {
            // The setup program may still hold its own file. It goes next time.
            if let Err(error) = updates.tidy().await {
                tracing::info!(%error, "the old file of an update stays for now");
            }
            let ready = updates.ready().await?;
            anyhow::Ok((updates.known(), ready))
        };
        self.run(look, cx, |session, found, cx| {
            let Some((known, ready)) = found else { return };
            let Known {
                offer,
                is_put_off,
                answered,
            } = known;
            let state = &mut session.updates;
            (state.offer, state.ready) = (offer, ready);
            (state.is_put_off, state.answered) = (is_put_off, answered);
            cx.notify();
        });
    }

    /// "Later". The settings go on speaking of it.
    pub fn put_off_update(&mut self, cx: &mut Context<Self>) {
        let (Some(updater), Some(offer)) = (&self.services.updates, &self.updates.offer) else {
            return;
        };
        let (updates, version) = (updater.updates.clone(), offer.version().clone());
        self.updates.is_put_off = true;
        self.updates.fault = None;
        self.updates.placing = Placing::default();
        self.services.runtime.spawn_blocking(move || {
            if let Err(error) = updates.put_off(&version) {
                tracing::warn!(%error, "the offer comes back at the next start");
            }
        });
        cx.notify();
    }

    /// "Letter is now 0.0.3" was read.
    pub fn close_arrival(&mut self, cx: &mut Context<Self>) {
        self.updates.arrived = None;
        cx.notify();
    }
}
