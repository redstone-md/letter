use std::sync::{Mutex, MutexGuard, PoisonError};

use letter_attention::SpamOpinion;
use letter_core::{AlternativeKind, StorageError, TomlFile};
use letter_mail::{Message, PendingMessage};
use letter_spam::{SpamClassifier, SpamEvidence, SpamModel, Verdict};

/// Connects the classifier to the rules and keeps it on disk. It moves nothing:
/// what it says is one reason among others.
pub struct SpamFilter {
    classifier: Mutex<SpamClassifier>,
    /// `None` in the demo, which must not write files.
    file: Option<TomlFile<SpamModel>>,
    /// From this score on, mail counts as spam.
    threshold: f32,
}

impl SpamFilter {
    pub fn load(file: TomlFile<SpamModel>, threshold: f32) -> Result<Self, StorageError> {
        Ok(Self {
            classifier: Mutex::new(SpamClassifier::new(file.load()?)),
            file: Some(file),
            threshold,
        })
    }

    pub fn in_memory(threshold: f32) -> Self {
        Self {
            classifier: Mutex::default(),
            file: None,
            threshold,
        }
    }

    /// The file was replaced, by an import.
    pub fn read_again(&self) -> Result<(), StorageError> {
        if let Some(file) = &self.file {
            let mut classifier = self.classifier();
            *classifier = SpamClassifier::new(file.load()?);
        }
        Ok(())
    }

    /// Learns from what the user said about one mail. Archive, delete, a star
    /// and bulk work say nothing about the sort of a mail and teach nothing.
    pub fn learn(&self, message: &Message, verdict: Verdict) -> Result<(), StorageError> {
        let mut classifier = self.classifier();
        classifier.learn(&seen_by_filter(message), verdict);
        self.save(&classifier)
    }

    /// Takes back one `learn` of the same mail.
    pub fn forget(&self, message: &Message, verdict: Verdict) -> Result<(), StorageError> {
        let mut classifier = self.classifier();
        classifier.forget(&seen_by_filter(message), verdict);
        self.save(&classifier)
    }

    /// The opinion of the trained filter, with the words behind it.
    pub fn opinion(&self, message: &PendingMessage) -> SpamOpinion {
        let content = &message.content;
        let body = [AlternativeKind::Plain, AlternativeKind::Html]
            .into_iter()
            .find_map(|kind| content.alternative(kind))
            .map_or("", |text| text.text.as_str());
        let sender = content.sender();
        let evidence = SpamEvidence {
            sender: &sender.email,
            name: &sender.name,
            subject: &content.subject,
            body,
            flagged_by_server: content.flagged_as_spam,
        };
        let classifier = self.classifier();
        let opinion = classifier.judge(&evidence);
        SpamOpinion {
            is_spam: opinion.score >= self.threshold,
            words: opinion.words,
            is_like_marked: classifier.is_like_marked(&evidence),
        }
    }

    /// Whether the user called mail with this name or subject spam.
    pub fn is_like_marked(&self, message: &Message) -> bool {
        self.classifier().is_like_marked(&seen_by_filter(message))
    }

    fn classifier(&self) -> MutexGuard<'_, SpamClassifier> {
        self.classifier
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, classifier: &SpamClassifier) -> Result<(), StorageError> {
        match &self.file {
            Some(file) => file.save(classifier.model()),
            None => Ok(()),
        }
    }
}

fn seen_by_filter(message: &Message) -> SpamEvidence<'_> {
    SpamEvidence {
        sender: &message.from.email,
        name: &message.from.name,
        subject: &message.subject,
        body: &message.body,
        flagged_by_server: false,
    }
}
