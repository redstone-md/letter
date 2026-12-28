use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use letter_core::Place;

use super::{intake::Intake, off_thread::with_store};
use crate::{
    domain::{error::MailError, message::MessageId, placement::Origin},
    infrastructure::storage::MailStore,
};

/// A message that was just stored.
pub(crate) struct Fresh {
    pub id: MessageId,
    /// Its complete source, when that was read.
    pub raw: Option<Arc<[u8]>>,
}

/// Takes stored messages through the analysis, in the order that `Intake`
/// describes. Synchronisation, repair and decisions all use it.
#[derive(Clone)]
pub struct Placer {
    store: Arc<MailStore>,
    intake: Arc<dyn Intake>,
}

impl Placer {
    pub fn new(store: Arc<MailStore>, intake: Arc<dyn Intake>) -> Self {
        Self { store, intake }
    }

    /// Places messages one after another on a blocking worker. One that cannot
    /// be analysed stays in Unclear and does not stop the rest. Messages that
    /// disappeared meanwhile are left out of the result.
    pub async fn place_all(
        &self,
        ids: Vec<MessageId>,
        origin: Origin,
    ) -> Result<Vec<(MessageId, Place)>, MailError> {
        let messages = ids.into_iter().map(|id| Fresh { id, raw: None });
        self.place_fresh(messages.collect(), origin).await
    }

    /// `place_all` for messages whose source is still at hand.
    pub(crate) async fn place_fresh(
        &self,
        messages: Vec<Fresh>,
        origin: Origin,
    ) -> Result<Vec<(MessageId, Place)>, MailError> {
        let placer = self.clone();
        with_store(&self.store, move |_| placer.each(messages, |_| Ok(origin))).await
    }

    /// Goes on where a program that ended left off: messages that were never
    /// analysed, and alerts that did not go out. Call it at the start and at
    /// each balance check. What fails again waits for the next call.
    pub async fn catch_up(&self, limit: usize) -> Result<Vec<(MessageId, Place)>, MailError> {
        let placer = self.clone();
        with_store(&self.store, move |store| {
            let mut ids = store.waiting(limit)?;
            ids.extend(store.unannounced(limit)?);
            let messages = ids.into_iter().map(|id| Fresh { id, raw: None });
            placer.each(messages.collect(), |id| store.origin_of(id))
        })
        .await
    }

    fn each(
        &self,
        messages: Vec<Fresh>,
        origin: impl Fn(MessageId) -> Result<Origin, MailError>,
    ) -> Result<Vec<(MessageId, Place)>, MailError> {
        let mut places = Vec::with_capacity(messages.len());
        let mut trouble = None;
        for Fresh { id, raw } in messages {
            match self.place_with(id, || origin(id), raw) {
                Ok(place) => places.push((id, place)),
                Err(MailError::MessageNotFound(_)) => {}
                // The rest is tried all the same: each of them that fails is
                // noted, and none may be forgotten because of another.
                Err(error) => trouble = trouble.or(Some(error)),
            }
        }
        trouble.map_or(Ok(places), Err)
    }

    /// Places one message and returns where it stands now. It blocks, and an
    /// `Intake` must not call it.
    ///
    /// A message whose alert did not go out yet is new, whatever `origin` says.
    pub fn place(&self, id: MessageId, origin: Origin) -> Result<Place, MailError> {
        self.place_with(id, || Ok(origin), None)
    }

    fn place_with(
        &self,
        id: MessageId,
        origin: impl FnOnce() -> Result<Origin, MailError>,
        raw: Option<Arc<[u8]>>,
    ) -> Result<Place, MailError> {
        let placed = origin().and_then(|origin| self.go_through(id, origin, raw));
        placed.inspect_err(|error| {
            if !matches!(error, MailError::MessageNotFound(_)) {
                self.intake.stalled(id, error);
            }
        })
    }

    fn go_through(
        &self,
        id: MessageId,
        origin: Origin,
        raw: Option<Arc<[u8]>>,
    ) -> Result<Place, MailError> {
        let _turn = self.store.analysis_turn();
        let mut message = self.store.pending(id)?;
        message.raw = match raw {
            None => self.store.kept_source(id)?.map(Arc::from),
            raw => raw,
        };
        let origin = match self.store.origin_of(id)? {
            Origin::New => Origin::New,
            _ => origin,
        };
        // A message must not be able to stop the program or the messages
        // behind it. The store is not touched inside, so nothing is left half
        // written there.
        let analysed = catch_unwind(AssertUnwindSafe(|| self.intake.pending(&message, origin)));
        let record = match analysed {
            Ok(Ok(record)) => record,
            Ok(Err(error)) => {
                tracing::warn!(%error, id = id.0, "a message waits for its analysis");
                self.intake.stalled(id, &error);
                return self.store.place_of(id);
            }
            Err(_) => {
                tracing::error!(id = id.0, "the analysis of a message broke off");
                self.store.mark_failed(id, self.intake.rule_version())?;
                return self.store.place_of(id);
            }
        };
        let stage = message.state.stage;
        if !self.store.save_analysis_of(id, &record, stage)? {
            return self.store.place_of(id);
        }
        match self.intake.placed(&message, &record, origin) {
            // Noted only now: a program that ends before finds the alert due.
            Ok(()) if origin == Origin::New => self.store.mark_announced(id)?,
            Ok(()) => {}
            Err(error) => {
                tracing::warn!(%error, id = id.0, "an alert waits");
                self.intake.stalled(id, &error);
            }
        }
        Ok(record.place)
    }
}
