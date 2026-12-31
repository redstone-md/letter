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
use letter_updates::{
    Arrived, CompleteFile, Known, LATER, Offer, Start, UpdateError, Version, is_still_later,
};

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
    /// "Later": only the settings speak of the offer until then.
    pub quiet_until: Option<DateTime<Utc>>,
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
    /// What was offered while a version was being put in place.
    late: Option<Option<Offer>>,
    /// Not before that moment does the daily question go out.
    next: Option<DateTime<Utc>>,
}

impl UpdateState {
    pub fn is_placing(&self) -> bool {
        matches!(self.placing, Placing::Working | Placing::Ending(_))
    }

    /// No answer could be used during an installation.
    pub fn may_ask(&self) -> bool {
        !self.is_asking && !self.is_placing()
    }

    /// Whether "Later" is over since now.
    fn end_rest(&mut self, now: DateTime<Utc>) -> bool {
        let is_over = |end: &mut DateTime<Utc>| !is_still_later(*end, now);
        self.quiet_until.take_if(is_over).is_some()
    }

    fn place(&mut self, placing: Placing) {
        self.placing = placing;
        if !self.is_placing()
            && let Some(offer) = self.late.take()
        {
            self.take_offer(offer);
        }
    }

    /// What became of the last step belongs to its version. Notes may be edited
    /// after a release without asking the user again.
    ///
    /// An installation goes on to its end first: a second one must not begin
    /// beside it.
    fn take_offer(&mut self, offer: Option<Offer>) {
        if self.is_placing() {
            self.late = Some(offer);
            return;
        }
        if self.offer.as_ref().map(Offer::version) != offer.as_ref().map(Offer::version) {
            self.untold = offer.as_ref().map(|offer| offer.version().clone());
            (self.ready, self.download, self.fault) = (None, None, None);
            (self.placing, self.quiet_until) = (Placing::default(), None);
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
        let mut not_placed = None;
        match updater.start.clone() {
            Start::Usual => {}
            Start::Arrived(arrived) => self.updates.arrived = Some(arrived),
            Start::NotPlaced(version) => not_placed = Some(UpdateError::NotPlaced { version }),
        }
        let updates = updater.updates.clone();
        let look = async move {
            // The setup program may still hold its own file. It goes next time.
            if let Err(error) = updates.tidy().await {
                tracing::info!(%error, "the old file of an update stays for now");
            }
            let ready = updates.ready().await?;
            anyhow::Ok((updates.known(), ready))
        };
        self.run(look, cx, move |session, found, cx| {
            let Some((known, ready)) = found else { return };
            let Known {
                offer,
                quiet_until,
                answered,
            } = known;
            let state = &mut session.updates;
            state.fault = state.fault.take().or(not_placed);
            // The disk may be slower than "Check now", whose answer is newer.
            if state.answered.is_none() {
                (state.offer, state.ready) = (offer, ready);
                (state.quiet_until, state.answered) = (quiet_until, answered);
            }
            cx.notify();
        });
    }

    /// "Later". The settings go on speaking of it.
    pub fn put_off_update(&mut self, cx: &mut Context<Self>) {
        let (Some(updater), Some(offer)) = (&self.services.updates, &self.updates.offer) else {
            return;
        };
        let (updates, version) = (updater.updates.clone(), offer.version().clone());
        self.updates.quiet_until = Some(Utc::now() + LATER);
        self.updates.fault = None;
        // A version that stands already still waits for its start.
        if !matches!(self.updates.placing, Placing::Placed(_)) {
            self.updates.placing = Placing::default();
        }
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
