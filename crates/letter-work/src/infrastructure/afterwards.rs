//! What is noted about letters beside their way out: a doubt, a wish for later.

use letter_attention::CaseId;
use letter_core::PortError;
use letter_mail::OutgoingId;
use rusqlite::params;

use crate::store::WorkStore;

impl WorkStore {
    /// What is left to do once a letter is out, and the case it is about.
    pub fn set_follow_up(
        &self,
        id: OutgoingId,
        wish: Option<&str>,
        case: Option<CaseId>,
    ) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE outbox SET follow_up = ?2, answers_case = ?3 WHERE id = ?1",
                params![id.0, wish, case.map(|case| case.0)],
            )?;
            Ok(())
        })
    }

    /// Nothing is left to do for a letter. Its case stays noted, because its
    /// copy may be judged again at any time.
    pub fn followed_up(&self, id: OutgoingId) -> Result<(), PortError> {
        self.write(|work| {
            work.execute("UPDATE outbox SET follow_up = NULL WHERE id = ?1", [id.0])?;
            Ok(())
        })
    }

    /// Makes a letter unclear again that the user wanted to send once more and
    /// took back. False when it is going out or is out.
    pub fn doubt_again(&self, id: OutgoingId) -> Result<bool, PortError> {
        self.write(|work| {
            let changed = work.execute(
                "UPDATE outbox SET state = 'unclear'
                 WHERE id = ?1 AND state NOT IN ('sending', 'sent')",
                [id.0],
            )?;
            Ok(changed > 0)
        })
    }

    /// The draft of a letter goes on without it.
    pub fn let_go_of_draft(&self, id: OutgoingId) -> Result<(), PortError> {
        self.write(|work| {
            work.execute("UPDATE outbox SET draft = NULL WHERE id = ?1", [id.0])?;
            Ok(())
        })
    }
}
