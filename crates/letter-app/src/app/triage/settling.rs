//! The second judgement of a first reading.
//!
//! A mailbox is read backwards, so its newest mail is judged while its senders
//! are strangers. When the rest is read, everything that stands in sight is
//! judged once more. A case that such mail opened may be taken back then, as
//! long as nobody has heard of it.

use chrono::Utc;
use letter_attention::{CaseId, Ledger, MessageKey, Place, PortError, SignalLog, Target};
use letter_mail::Origin;
use letter_work::WorkStore;

use super::{Desk, Fault, affected::Affected};

/// The note that mail waits for its second judgement. It outlives the program.
pub const UNSETTLED: &str = "history/settle";

/// Remembers what was judged with too little history.
pub(super) struct Settling<'a> {
    pub work: &'a WorkStore,
    pub affected: &'a Affected,
}

impl Settling<'_> {
    /// Whether the mail may stand in sight only because its sender was unknown.
    pub fn note(&self, key: &MessageKey, place: Place, origin: Origin) -> Result<(), PortError> {
        if origin != Origin::History || !matches!(place, Place::Unclear | Place::NeedsMe) {
            return Ok(());
        }
        if self.affected.hold_unsettled([key.clone()]) {
            self.work.note(&[(UNSETTLED.into(), Utc::now())])?;
        }
        Ok(())
    }

    /// Takes back what an unsettled mail opened, before it is judged again. The
    /// user may have decided about it meanwhile, and then it stays. Returns the
    /// case that is gone.
    pub fn take_back(&self, key: &MessageKey, origin: Origin) -> Result<Option<CaseId>, PortError> {
        if origin == Origin::Again
            && self.affected.is_settling(key)
            && self.work.decision(&Target::Mail(key.clone()))?.is_none()
        {
            return self.work.withdraw_case(key);
        }
        Ok(None)
    }
}

impl Desk {
    /// Goes on with what a program that ended did not finish.
    pub(super) fn settle_the_rest(&self) -> Result<(), Fault> {
        if self.work.signals()?.contains_key(UNSETTLED) {
            for place in [Place::NeedsMe, Place::Unclear] {
                let standing = self.repair.standing_in(place, None)?;
                self.affected.hold_unsettled(standing);
            }
        }
        Ok(())
    }

    /// Nothing waits any more.
    pub(super) fn all_settled(&self) -> Result<(), Fault> {
        if self.work.signals()?.contains_key(UNSETTLED) {
            self.work.forget(&[UNSETTLED.into()])?;
        }
        Ok(())
    }
}
