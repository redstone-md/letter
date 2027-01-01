use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use letter_core::Place;

use super::{
    intake::Intake,
    off_thread::with_store,
    settling::{Analysed, Placed},
};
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

    /// Places messages one after another away from the network. One that cannot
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
        let mut placed = Placed::default();
        for some in groups(messages) {
            let is_urgent = origin == Origin::New;
            let placer = self.clone();
            let some = with_store(&self.store, move |_| {
                if !is_urgent {
                    placer.look_up(&some);
                }
                Ok(some)
            });
            let (some, placer) = (some.await?, self.clone());
            let turn = move || placer.place_some(some, &|_| Ok(origin));
            let done = self.store.judging().run_later(is_urgent, turn).await;
            placed.add(done.ok_or(MailError::Interrupted)?);
        }
        let done = placed.end();
        if let Err(error) = &done {
            self.store.heed(error);
        }
        done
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
            let known = placer.store.clone();
            placer.each(messages.collect(), move |id| known.origin_of(id))
        })
        .await
    }

    /// Places many messages, each with its own origin, and goes on behind one
    /// that fails. It blocks, and an `Intake` must not call it.
    pub fn place_many(
        &self,
        ids: Vec<MessageId>,
        origin: impl Fn(MessageId) -> Result<Origin, MailError> + Clone + Send + 'static,
    ) -> Result<(), MailError> {
        let messages = ids.into_iter().map(|id| Fresh { id, raw: None });
        self.each(messages.collect(), origin).map(drop)
    }

    fn each(
        &self,
        messages: Vec<Fresh>,
        origin: impl Fn(MessageId) -> Result<Origin, MailError> + Clone + Send + 'static,
    ) -> Result<Vec<(MessageId, Place)>, MailError> {
        let mut placed = Placed::default();
        for some in groups(messages) {
            self.look_up(&some);
            let (placer, origin) = (self.clone(), origin.clone());
            let turn = move || placer.place_some(some, &origin);
            placed.add(self.store.judging().run(false, turn));
        }
        placed.end()
    }

    /// Places one message and returns where it stands now. It blocks, and an
    /// `Intake` must not call it.
    ///
    /// A message whose alert did not go out yet is new, whatever `origin` says.
    pub fn place(&self, id: MessageId, origin: Origin) -> Result<Place, MailError> {
        let placer = self.clone();
        let turn = move || placer.place_some(vec![Fresh { id, raw: None }], &|_| Ok(origin));
        let placed = self.store.judging().run(true, turn);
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
        for message in messages {
            let id = message.id;
            match origin(id).and_then(|origin| self.true_origin(id, origin)) {
                // Its alert does not wait for the others.
                Ok(Origin::New) => {
                    let analysed = self.analyse(&message, Origin::New);
                    placed.extend(self.finish(vec![(id, analysed)]));
                }
                Ok(origin) => old.push((message, origin)),
                Err(error) => placed.push((id, Err(error))),
            }
        }
        placed.extend(self.finish(self.analyse_together(&old)));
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

    /// Asks the network about messages before their turn, so that no other
    /// waits for the answers. Without them the analysis asks for itself.
    fn look_up(&self, messages: &[Fresh]) {
        for one in messages {
            let has_source = || self.store.has_source(one.id).unwrap_or(false);
            if one.raw.is_none() && !has_source() {
                continue;
            }
            if let Ok(message) = self.load(one)
                && self.intake.may_wait(&message)
                && catch_unwind(AssertUnwindSafe(|| self.intake.look_up(&message))).is_err()
            {
                tracing::error!(id = one.id.0, "a look at the network broke off");
            }
        }
    }

    /// What the analyses write is stored at once, which spares the disk.
    fn analyse_together(&self, messages: &[(Fresh, Origin)]) -> Vec<(MessageId, Outcome)> {
        let mut done = Vec::with_capacity(messages.len());
        let stored = self.intake.together(&mut || {
            let analysed = messages.iter();
            done.extend(analysed.map(|(one, origin)| (one.id, self.analyse(one, *origin))));
        });
        if let Err(error) = stored {
            tracing::warn!(%error, "some messages wait for their analysis");
            for (one, _) in messages {
                self.intake.stalled(one.id, &error);
            }
            return messages.iter().map(|(one, _)| (one.id, Ok(None))).collect();
        }
        done
    }

    fn analyse(&self, fresh: &Fresh, origin: Origin) -> Outcome {
        let message = self.load(fresh)?;
        self.judge(message, origin)
    }

    fn load(&self, fresh: &Fresh) -> Result<PendingMessage, MailError> {
        let mut message = self.store.pending(fresh.id)?;
        message.raw = match &fresh.raw {
            None => self.store.kept_source(fresh.id)?.map(Arc::from),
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

/// Those that are placed before others get a turn.
fn groups(messages: Vec<Fresh>) -> impl Iterator<Item = Vec<Fresh>> {
    let mut messages = messages.into_iter();
    std::iter::from_fn(move || {
        let some: Vec<_> = messages.by_ref().take(TOGETHER).collect();
        (!some.is_empty()).then_some(some)
    })
}

/// `None` when the message stays where it stands until it can be analysed.
type Outcome = Result<Option<Box<Analysed>>, MailError>;
