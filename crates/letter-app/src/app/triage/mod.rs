//! Connects the mail store with the rules and the cases: every message goes
//! through here on its way to a place, and every decision of the user.

use std::sync::Arc;

use chrono::Utc;
use letter_mail::{Intake, LocalSignatureCheck, MailStore};
use letter_work::WorkStore;

mod affected;
mod balance;
mod caretaker;
mod comeback;
mod command;
mod consequences;
mod crediting;
mod crew;
mod decisions;
mod evidence;
mod fault;
mod finishing;
mod intake;
mod kept;
mod learning;
mod mailbox_notes;
mod mending;
mod new_date;
mod prospect;
mod quieting;
mod reach;
mod relearning;
mod repair;
mod resting;
mod stalled;
#[cfg(test)]
mod tests;
mod troubles;
mod undo;
mod unproven;

pub use balance::Balance;
pub use caretaker::{Caretaker, DeskEvent, Errand};
pub use command::{Command, Move, Receipt, Wait};
pub use crew::{COPIES, Crew};
pub use decisions::Decisions;
pub use evidence::EvidenceMaker;
pub use fault::Fault;
pub use finishing::Finished;
pub use mailbox_notes::MailboxNotes;
pub use prospect::{Extent, Prospect};
pub use quieting::{
    Agreement, Consent, READING, Rehearsal, RehearsedMail, RehearsedText, Rehearser, Role, Tried,
    WINDOW, Why, kept_target,
};
pub use stalled::Unexamined;

use self::{
    affected::Affected, comeback::Comeback, intake::TriageIntake, repair::Repair,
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
    affected: Arc<Affected>,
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
        let evidence = Arc::new(EvidenceMaker::new(store.clone(), spam.clone(), signatures));
        let affected = Arc::new(Affected::default());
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
            rehearser: Rehearser::new(store.clone(), work.clone(), evidence.clone()),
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

    /// Goes on until nothing waits or depends on something that changed, and
    /// counts. For a dry run, which has an end.
    pub fn finish(&self) -> Result<Balance, Fault> {
        self.repair.catch_up()?;
        self.troubles.look(Utc::now())?;
        // Mail that keeps changing the places of others must not go on for ever.
        for _ in 0..MOST_TURNS {
            if self.repair.settle()? == 0 {
                break;
            }
        }
        Balance::check(&self.store, &self.repair)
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

    /// Analyses everything that waits, at once. For the demo and for tests.
    pub fn catch_up(&self) -> Result<(), Fault> {
        self.repair.catch_up()?;
        self.repair.settle()?;
        Ok(())
    }
}
