//! Learns the history of senders from the mail that is here, after `work.db` was
//! lost. Without it a provider of many years is a stranger, and his demands
//! wait in Unclear.

use chrono::Utc;
use letter_attention::SignalLog;
use letter_mail::{MailError, MessageId};

use super::{Desk, Fault, repair::Repair};

/// The note that the history is not complete. It outlives the program.
const UNFINISHED: &str = "history/relearn";
/// Messages of one step.
pub(super) const STEP: usize = 50;

impl Desk {
    /// The cases are older than the mail now. The caretaker does it, also after
    /// a restart.
    pub fn learn_everything_again(&self) -> Result<(), Fault> {
        Ok(self.work.note(&[(UNFINISHED.into(), Utc::now())])?)
    }

    /// Where to begin, when there is something to learn again.
    pub(super) fn begin_relearning(&self) -> Result<Option<MessageId>, Fault> {
        if self.work.needed_program().is_some() {
            return Ok(None);
        }
        if self.work.recovery().is_some() {
            self.work.note(&[(UNFINISHED.into(), Utc::now())])?;
        }
        let is_unfinished = self.work.signals()?.contains_key(UNFINISHED);
        Ok(is_unfinished.then_some(MessageId(0)))
    }

    /// Learns from the next messages, the oldest first, and returns the last
    /// one. `None` at the end; everything recent is judged again then.
    pub(super) fn relearn(&self, after: MessageId) -> Result<Option<MessageId>, Fault> {
        let ids = self.store.ids_after(after, STEP)?;
        for id in &ids {
            match self.store.pending(*id) {
                // Everything recent is judged again at the end.
                Ok(message) => drop(self.intake.learn(&message)?),
                Err(MailError::MessageNotFound(_)) => {}
                Err(error) => return Err(error.into()),
            }
        }
        if let Some(last) = ids.last() {
            return Ok(Some(*last));
        }
        self.repair.judge_since(Utc::now() - Repair::RULES_REACH)?;
        self.work.forget(&[UNFINISHED.into()])?;
        Ok(None)
    }
}
