use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use letter_core::Place;

use super::{intake::Intake, off_thread::with_store, settling::Analysed};
use crate::{
    domain::{
        error::MailError,
        message::{MessageId, PendingMessage},
        placement::Origin,
    },
    infrastructure::storage::MailStore,
};

/// Messages whose analyses are stored at once. Whoever waits for his turn waits
/// for so many, but each group writes the same pages of the files again.
const TOGETHER: usize = 100;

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
    pub(super) store: Arc<MailStore>,
    pub(super) intake: Arc<dyn Intake>,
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

    /// Places many messages, each with its own origin, and goes on behind one
    /// that fails. It blocks, and an `Intake` must not call it.
    pub fn place_many(
        &self,
        ids: Vec<MessageId>,
        origin: impl Fn(MessageId) -> Result<Origin, MailError>,
    ) -> Result<(), MailError> {
        let messages = ids.into_iter().map(|id| Fresh { id, raw: None });
        self.each(messages.collect(), origin).map(drop)
    }

    fn each(
        &self,
        messages: Vec<Fresh>,
        origin: impl Fn(MessageId) -> Result<Origin, MailError>,
    ) -> Result<Vec<(MessageId, Place)>, MailError> {
        let mut places = Vec::with_capacity(messages.len());
        let mut trouble = None;
        let mut messages = messages.into_iter().peekable();
        while messages.peek().is_some() {
            let some = messages.by_ref().take(TOGETHER).collect();
            for (id, placed) in self.place_some(some, &origin) {
                match placed {
                    Ok(place) => places.push((id, place)),
                    Err(MailError::MessageNotFound(_)) => {}
                    // The rest is tried all the same: each of them that fails
                    // is noted, and none may be forgotten because of another.
                    Err(error) => trouble = trouble.or(Some(error)),
                }
            }
        }
        trouble.map_or(Ok(places), Err)
    }

    /// Places one message and returns where it stands now. It blocks, and an
    /// `Intake` must not call it.
    ///
    /// A message whose alert did not go out yet is new, whatever `origin` says.
    pub fn place(&self, id: MessageId, origin: Origin) -> Result<Place, MailError> {
        let placed = self.place_some(vec![Fresh { id, raw: None }], &|_| Ok(origin));
        let place = placed.into_iter().next().map(|(_, place)| place);
        place.unwrap_or(Err(MailError::MessageNotFound(id.0)))
    }

    fn place_some(
        &self,
        messages: Vec<Fresh>,
        origin: &impl Fn(MessageId) -> Result<Origin, MailError>,
    ) -> Vec<(MessageId, Result<Place, MailError>)> {
        let _turn = self.store.analysis_turn();
        let mut placed = Vec::with_capacity(messages.len());
        let mut old = Vec::new();
        for Fresh { id, raw } in messages {
            match origin(id).and_then(|origin| self.true_origin(id, origin)) {
                // Its alert does not wait for the others.
                Ok(Origin::New) => {
                    let analysed = self.analyse(Waiting::new(id, Origin::New, raw));
                    placed.extend(self.finish(vec![(id, analysed)]));
                }
                Ok(origin) => old.push(Waiting::new(id, origin, raw)),
                Err(error) => placed.push((id, Err(error))),
            }
        }
        placed.extend(self.finish(self.analyse_together(old)));
        for (id, result) in &placed {
            if let Err(error) = result
                && !matches!(error, MailError::MessageNotFound(_))
            {
                self.intake.stalled(*id, error);
            }
        }
        placed
    }

    /// A message whose alert did not go out yet is new.
    fn true_origin(&self, id: MessageId, origin: Origin) -> Result<Origin, MailError> {
        Ok(match self.store.origin_of(id)? {
            Origin::New => Origin::New,
            _ => origin,
        })
    }

    /// What the analyses write is stored at once, which spares the disk. Those
    /// that may wait for the network come last and alone.
    fn analyse_together(&self, mut messages: Vec<Waiting>) -> Vec<(MessageId, Outcome)> {
        let ids: Vec<_> = messages.iter().map(|waiting| waiting.id).collect();
        let mut done = Vec::with_capacity(ids.len());
        let mut slow = Vec::new();
        let stored = self.intake.together(&mut || {
            for mut waiting in std::mem::take(&mut messages) {
                let id = waiting.id;
                match self.load(&mut waiting) {
                    Ok(message) if self.intake.may_wait(&message) => slow.push(waiting),
                    Ok(message) => done.push((id, self.judge(message, waiting.origin))),
                    Err(error) => done.push((id, Err(error))),
                }
            }
        });
        if let Err(error) = stored {
            tracing::warn!(%error, "some messages wait for their analysis");
            for id in &ids {
                self.intake.stalled(*id, &error);
            }
            return ids.into_iter().map(|id| (id, Ok(None))).collect();
        }
        done.extend(slow.into_iter().map(|one| (one.id, self.analyse(one))));
        done
    }

    fn analyse(&self, mut waiting: Waiting) -> Outcome {
        let message = self.load(&mut waiting)?;
        self.judge(message, waiting.origin)
    }

    fn load(&self, waiting: &mut Waiting) -> Result<PendingMessage, MailError> {
        let mut message = self.store.pending(waiting.id)?;
        message.raw = match &waiting.raw {
            None => self.store.kept_source(waiting.id)?.map(Arc::from),
            raw => raw.clone(),
        };
        Ok(message)
    }

    fn judge(&self, message: PendingMessage, origin: Origin) -> Outcome {
        let id = message.id;
        // A message must not be able to stop the program or the messages
        // behind it. The store is not touched inside, so nothing is left half
        // written there.
        let analysed = catch_unwind(AssertUnwindSafe(|| self.intake.pending(&message, origin)));
        match analysed {
            // The source may be large, and others are read before it goes.
            Ok(Ok(record)) => Ok(Some(Box::new(Analysed {
                message: PendingMessage {
                    raw: None,
                    ..message
                },
                record,
                origin,
            }))),
            Ok(Err(error)) => {
                tracing::warn!(%error, id = id.0, "a message waits for its analysis");
                self.intake.stalled(id, &error);
                Ok(None)
            }
            Err(_) => {
                tracing::error!(id = id.0, "the analysis of a message broke off");
                self.store.mark_failed(id, self.intake.rule_version())?;
                Ok(None)
            }
        }
    }

    fn finish(
        &self,
        outcomes: Vec<(MessageId, Outcome)>,
    ) -> Vec<(MessageId, Result<Place, MailError>)> {
        let mut placed = Vec::new();
        let mut analysed = Vec::new();
        for (id, outcome) in outcomes {
            match outcome {
                Ok(Some(one)) => analysed.push(*one),
                Ok(None) => placed.push((id, self.store.place_of(id))),
                Err(error) => placed.push((id, Err(error))),
            }
        }
        placed.extend(self.settle(analysed));
        placed
    }
}

/// `None` when the message stays where it stands until it can be analysed.
type Outcome = Result<Option<Box<Analysed>>, MailError>;

/// A message before its analysis.
struct Waiting {
    id: MessageId,
    origin: Origin,
    raw: Option<Arc<[u8]>>,
}

impl Waiting {
    fn new(id: MessageId, origin: Origin, raw: Option<Arc<[u8]>>) -> Self {
        Self { id, origin, raw }
    }
}
