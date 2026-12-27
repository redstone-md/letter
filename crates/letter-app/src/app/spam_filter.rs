use std::sync::{Mutex, PoisonError};

use letter_core::{StorageError, TomlFile};
use letter_mail::{IncomingMessage, Message, MessageFilter};
use letter_spam::{SpamClassifier, SpamEvidence, SpamModel, Verdict};

/// Connects the classifier to synchronisation and keeps it on disk.
pub struct SpamFilter {
    classifier: Mutex<SpamClassifier>,
    /// `None` in the demo, which must not write files.
    file: Option<TomlFile<SpamModel>>,
}

impl SpamFilter {
    pub fn load(file: TomlFile<SpamModel>) -> Result<Self, StorageError> {
        Ok(Self {
            classifier: Mutex::new(SpamClassifier::new(file.load()?)),
            file: Some(file),
        })
    }

    pub fn in_memory() -> Self {
        Self {
            classifier: Mutex::default(),
            file: None,
        }
    }

    pub fn learn(&self, message: &Message, verdict: Verdict) -> Result<(), StorageError> {
        let mut classifier = self
            .classifier
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        classifier.learn(
            &SpamEvidence {
                sender: &message.from.email,
                subject: &message.subject,
                body: &message.body,
                flagged_by_server: false,
            },
            verdict,
        );
        match &self.file {
            Some(file) => file.save(classifier.model()),
            None => Ok(()),
        }
    }
}

impl MessageFilter for SpamFilter {
    fn score(&self, message: &IncomingMessage) -> f32 {
        self.classifier
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .score(&SpamEvidence {
                sender: &message.from.email,
                subject: &message.subject,
                body: &message.body,
                flagged_by_server: message.flagged_as_spam,
            })
    }
}
