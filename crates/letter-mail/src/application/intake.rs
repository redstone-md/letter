use std::error::Error;

use letter_core::{Place, PortError};

use crate::domain::{
    message::{MessageId, PendingMessage},
    placement::{AnalysisRecord, Origin},
};

/// Port through which every received message is analysed.
///
/// `letter-mail` knows neither the rules nor the cases behind it. The order of
/// the calls is the write order that survives a crash at any point:
///
/// 1. `mail.db` has the message in Unclear, waiting.
/// 2. `pending` analyses it and writes to `work.db`.
/// 3. `mail.db` stores the returned record in one transaction.
/// 4. `placed` sends what became due.
///
/// Several messages may go through a step together, and their records be stored
/// at once, before the next step begins.
///
/// Both methods may run again for the same message after a crash, so both must
/// lead to the same result when repeated. They run on a blocking worker.
pub trait Intake: Send + Sync {
    /// The version of the rules, noted at a message whose analysis broke off,
    /// so that only newer rules try it again.
    fn rule_version(&self) -> u32;

    /// Runs `analyse`, which calls `pending` for several messages that are not
    /// new, and stores what they write at once. An error means that nothing of
    /// it was stored. The default only runs it.
    fn together(&self, analyse: &mut dyn FnMut()) -> Result<(), PortError> {
        analyse();
        Ok(())
    }

    /// Whether `pending` may wait for the network for this message. `look_up`
    /// is then called before `together`, where others wait for the stores.
    fn may_wait(&self, _message: &PendingMessage) -> bool {
        false
    }

    /// Asks the network what the next `pending` for this message has to know.
    /// The default does nothing.
    fn look_up(&self, _message: &PendingMessage) {}

    /// Decides the place. An error leaves the message waiting in Unclear, and
    /// `stalled` hears of it.
    fn pending(
        &self,
        message: &PendingMessage,
        origin: Origin,
    ) -> Result<AnalysisRecord, PortError>;

    /// The record is stored: alerts may go out. The default does nothing.
    fn placed(
        &self,
        _message: &PendingMessage,
        _record: &AnalysisRecord,
        _origin: Origin,
    ) -> Result<(), PortError> {
        Ok(())
    }

    /// The message, its record or its alert could not be stored. It is tried
    /// again at the next start or balance check at the latest; whoever can do
    /// it sooner notes the message here. The default does nothing.
    fn stalled(&self, _id: MessageId, _reason: &(dyn Error + 'static)) {}
}

/// Leaves every message where unanalysed mail stands: visible, in Unclear.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoIntake;

impl Intake for NoIntake {
    fn rule_version(&self) -> u32 {
        0
    }

    fn pending(&self, _: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        Ok(AnalysisRecord {
            place: Place::Unclear,
            ..AnalysisRecord::default()
        })
    }
}
