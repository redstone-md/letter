//! What is noted about letters beside their way out: a doubt, a wish for later.

use letter_core::PortError;
use letter_mail::{OutgoingId, SendResult};
use rusqlite::params;

use super::columns::Json;
use crate::store::WorkStore;

impl WorkStore {
    /// What is left to do once a letter is out; `None` when it is done.
    pub fn set_follow_up(&self, id: OutgoingId, wish: Option<&str>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE outbox SET follow_up = ?2 WHERE id = ?1",
                params![id.0, wish],
            )?;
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

    /// An earlier text of this letter may have arrived.
    pub fn keep_doubt(&self, id: OutgoingId, result: &SendResult) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE outbox SET result = ?2 WHERE id = ?1 AND state = 'held'",
                params![id.0, Json(result)],
            )?;
            Ok(())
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
