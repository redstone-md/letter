//! Connects the mail store with the rules and the cases: every message goes
//! through here on its way to a place, and every decision of the user.

use std::sync::Arc;

use letter_mail::{Intake, LocalSignatureCheck, MailStore, MessageId};
use letter_work::WorkStore;

mod accounts;
mod affected;
mod aliases;
mod authorship;
mod balance;
mod caretaker;
mod comeback;
mod command;
mod consequences;
mod crediting;
mod crew;
mod deciding;
mod decisions;
mod evidence;
mod fault;
mod finishing;
mod intake;
mod kept;
mod learning;
mod left;
mod lessons;
mod mailbox_notes;
mod mending;
mod new_date;
mod prospect;
mod putting_back;
mod quieting;
mod reach;
mod relearning;
mod repair;
mod resting;
mod settling;
mod stalled;
#[cfg(test)]
mod tests;
mod troubles;
mod undo;
mod unproven;
mod walks;

pub use balance::Balance;
pub use caretaker::{Caretaker, DeskEvent, Errand};
pub use command::{Command, Move, Receipt, Wait};
pub use crew::{COPIES, Crew};
pub use decisions::Decisions;
pub use evidence::EvidenceMaker;
pub use fault::Fault;
pub use finishing::Finished;
pub use kept::PROVIDER_EMPTIES;
pub use mailbox_notes::MailboxNotes;
pub use prospect::{Extent, Prospect};
pub use quieting::{
    Agreement, Consent, Glance, READING, Rehearsal, RehearsedMail, RehearsedText, Rehearser, Role,
    Tried, WINDOW, Why, kept_target,
};
pub use settling::UNSETTLED;
pub use stalled::Unexamined;

use self::{
    affected::Affected, aliases::Aliases, comeback::Comeback, intake::TriageIntake, repair::Repair,
    troubles::Troubles,
};
use super::spam_filter::SpamFilter;

/// Everything that decides where mail stands, put together once.
pub struct Desk {
    pub evidence: Arc<EvidenceMaker>,
    pub decisions: Decisions,
    pub rehearser: Rehearser,
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    intake: Arc<TriageIntake>,
    pub(crate) affected: Arc<Affected>,
    comeback: Arc<Comeback>,
    repair: Arc<Repair>,
    troubles: Arc<Troubles>,
    notes: MailboxNotes,
}

impl Desk {
    pub fn new(
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
        spam: Arc<SpamFilter>,
        signatures: LocalSignatureCheck,
    ) -> Self {
        let affected = Arc::new(Affected::default());
        let evidence = Arc::new(EvidenceMaker::new(
            store.clone(),
            spam.clone(),
            Aliases::new(store.clone(), work.clone(), affected.clone()),
            signatures,
        ));
        let comeback = Arc::new(Comeback::new(store.clone(), work.clone(), affected.clone()));
        let troubles = Arc::new(Troubles::new(
            work.clone(),
            comeback.clone(),
            affected.clone(),
        ));
        let intake = Arc::new(TriageIntake::new(
            store.clone(),
            work.clone(),
            evidence.clone(),
            comeback.clone(),
            affected.clone(),
            troubles.clone(),
        ));
        let repair = Arc::new(Repair::new(
            store.clone(),
            work.clone(),
            intake.clone(),
            affected.clone(),
        ));
        Self {
            decisions: Decisions::new(
                store.clone(),
                work.clone(),
                spam,
                repair.clone(),
                comeback.clone(),
            ),
            rehearser: Rehearser::new(
                store.clone(),
                work.clone(),
                evidence.clone(),
                affected.clone(),
            ),
            notes: MailboxNotes::new(store.clone(), work.clone()),
            evidence,
            store,
            work,
            intake,
            affected,
            comeback,
            repair,
            troubles,
        }
    }

    /// What synchronisation hands new messages to.
    pub fn intake(&self) -> Arc<dyn Intake> {
        self.intake.clone()
    }

    /// Examines what failed before and is due. True when some of it stands in
    /// its place now.
    fn try_again(&self) -> Result<bool, Fault> {
        let stalled = &self.intake.stalled;
        for id in stalled.due() {
            if let Err(error) = self.repair.examine(id) {
                // It noted itself again.
                tracing::debug!(%error, "a message still waits");
            }
        }
        let was_examined = stalled.tried();
        // Judgements that failed with it wait for a sign.
        self.affected.remind();
        Ok(was_examined)
    }

    /// Whether something changed for this mail and it waits to be judged again.
    pub fn is_judged_soon(&self, id: MessageId) -> Result<bool, Fault> {
        let rows = self.store.rows_of(&[id])?;
        Ok(rows.first().is_some_and(|row| self.affected.has(&row.key)))
    }

    /// Analyses everything that waits, at once. For the demo and for tests.
    pub fn catch_up(&self) -> Result<(), Fault> {
        self.repair.catch_up()?;
        self.repair.settle()?;
        Ok(())
    }
}
