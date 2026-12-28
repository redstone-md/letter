use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use letter_core::Place;

use super::{intake::Intake, off_thread::with_store};
use crate::{
    domain::{
        error::MailError,
        message::{MessageId, PendingMessage},
        placement::{AnalysisRecord, Origin},
    },
    infrastructure::storage::MailStore,
};

/// Messages whose analyses are stored at once. Whoever waits for his turn waits
/// for so many.
const TOGETHER: usize = 25;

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
        let mut analysed = Vec::new();
        for Fresh { id, raw } in messages {
            match origin(id).and_then(|origin| self.analyse(id, origin, raw)) {
                // Its alert does not wait for the others.
                Ok(Step::Analysed(one)) if one.origin == Origin::New => {
                    placed.extend(self.settle(vec![*one]));
                }
                Ok(Step::Analysed(one)) => analysed.push(*one),
                Ok(Step::Stays) => placed.push((id, self.store.place_of(id))),
                Err(error) => placed.push((id, Err(error))),
            }
        }
        placed.extend(self.settle(analysed));
        for (id, result) in &placed {
            if let Err(error) = result
                && !matches!(error, MailError::MessageNotFound(_))
            {
                self.intake.stalled(*id, error);
            }
        }
        placed
    }

    fn analyse(
        &self,
        id: MessageId,
        origin: Origin,
        raw: Option<Arc<[u8]>>,
    ) -> Result<Step, MailError> {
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
        match analysed {
            // The source may be large, and others are read before it goes.
            Ok(Ok(record)) => Ok(Step::Analysed(Box::new(Analysed {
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
                Ok(Step::Stays)
            }
            Err(_) => {
                tracing::error!(id = id.0, "the analysis of a message broke off");
                self.store.mark_failed(id, self.intake.rule_version())?;
                Ok(Step::Stays)
            }
        }
    }

    /// Stores what the analysis said, and only then lets the alerts go.
    fn settle(&self, analysed: Vec<Analysed>) -> Vec<(MessageId, Result<Place, MailError>)> {
        let records: Vec<_> = analysed
            .iter()
            .map(|one| (one.message.id, &one.record, one.message.state.stage))
            .collect();
        let saved = match self.store.save_analyses(&records) {
            Ok(saved) => saved,
            // What is wrong with one must not hold up the others.
            Err(_) if analysed.len() > 1 => {
                let alone = analysed.into_iter().flat_map(|one| self.settle(vec![one]));
                return alone.collect();
            }
            Err(error) => {
                let id = analysed.first().map(|one| one.message.id);
                return id.map(|id| (id, Err(error))).into_iter().collect();
            }
        };
        let placed = analysed.iter().zip(saved).map(|(one, is_saved)| {
            let id = one.message.id;
            // More was read meanwhile, or the message is gone.
            let place = if is_saved {
                self.announce(one)
            } else {
                self.store.place_of(id)
            };
            (id, place)
        });
        placed.collect()
    }

    fn announce(&self, one: &Analysed) -> Result<Place, MailError> {
        let id = one.message.id;
        match self.intake.placed(&one.message, &one.record, one.origin) {
            // Noted only now: a program that ends before finds the alert due.
            Ok(()) if one.origin == Origin::New => self.store.mark_announced(id)?,
            Ok(()) => {}
            Err(error) => {
                tracing::warn!(%error, id = id.0, "an alert waits");
                self.intake.stalled(id, &error);
            }
        }
        Ok(one.record.place)
    }
}

/// How far a message came before anything about it was stored.
enum Step {
    Analysed(Box<Analysed>),
    /// It stays where it stands until it can be analysed.
    Stays,
}

struct Analysed {
    message: PendingMessage,
    record: AnalysisRecord,
    origin: Origin,
}
