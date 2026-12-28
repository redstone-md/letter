use std::sync::{Arc, Mutex, PoisonError};

use letter_core::{AlternativeKind, Place, PortError, StorageError, TomlFile};
use letter_mail::{AnalysisRecord, FolderRole, Intake, Message, Origin, PendingMessage};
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

    /// From 0 (wanted) to 1 (spam).
    fn score(&self, message: &PendingMessage) -> f32 {
        let content = &message.content;
        let body = [AlternativeKind::Plain, AlternativeKind::Html]
            .into_iter()
            .find_map(|kind| content.alternative(kind))
            .map_or("", |text| text.text.as_str());
        self.classifier
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .score(&SpamEvidence {
                sender: &content.sender().email,
                subject: &content.subject,
                body,
                flagged_by_server: content.flagged_as_spam,
            })
    }
}

/// Sorts new inbox mail into spam and the rest, which stays Unclear until
/// there are rules that know more.
pub struct SpamIntake {
    filter: Arc<SpamFilter>,
    threshold: f32,
}

impl SpamIntake {
    pub fn new(filter: Arc<SpamFilter>, threshold: f32) -> Self {
        Self { filter, threshold }
    }
}

impl Intake for SpamIntake {
    fn rule_version(&self) -> u32 {
        0
    }

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        let is_spam =
            message.role == FolderRole::Inbox && self.filter.score(message) >= self.threshold;
        Ok(AnalysisRecord {
            place: if is_spam { Place::Spam } else { Place::Unclear },
            ..AnalysisRecord::default()
        })
    }
}
