//! The second half of placing: the record first, then the alert.

use letter_core::Place;

use super::placer::Placer;
use crate::domain::{
    error::MailError,
    message::{MessageId, PendingMessage},
    placement::{AnalysisRecord, Origin},
};

impl Placer {
    /// Stores what the analysis said, and only then lets the alerts go.
    pub(super) fn settle(
        &self,
        analysed: Vec<Analysed>,
    ) -> Vec<(MessageId, Result<Place, MailError>)> {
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

/// A message with what the analysis said, before that is stored.
pub(super) struct Analysed {
    pub message: PendingMessage,
    pub record: AnalysisRecord,
    pub origin: Origin,
}

/// Where messages stand now.
#[derive(Default)]
pub(super) struct Placed {
    places: Vec<(MessageId, Place)>,
    trouble: Option<MailError>,
}

impl Placed {
    pub fn add(&mut self, some: Vec<(MessageId, Result<Place, MailError>)>) {
        for (id, placed) in some {
            match placed {
                Ok(place) => self.places.push((id, place)),
                Err(MailError::MessageNotFound(_)) => {}
                // The rest is tried all the same: each of them that fails
                // is noted, and none may be forgotten because of another.
                Err(error) => self.trouble = self.trouble.take().or(Some(error)),
            }
        }
    }

    pub fn end(self) -> Result<Vec<(MessageId, Place)>, MailError> {
        self.trouble.map_or(Ok(self.places), Err)
    }
}
