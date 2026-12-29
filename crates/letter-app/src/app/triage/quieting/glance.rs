//! The first answer to Q: how much mail there is, before any of it is tried.

use chrono::Utc;
use letter_mail::{MessageId, MessageSummary};

use super::{
    examples::{WINDOW, newsletter_of, target_of},
    rehearsal::Rehearser,
};
use crate::app::triage::Fault;

/// Mails that a glance names; more do not fit.
const GLANCE: usize = 12;

/// What stands there until the preview is ready.
#[derive(Debug, Clone)]
pub struct Glance {
    pub who: String,
    pub is_newsletter: bool,
    pub count: usize,
    pub newest: Vec<MessageSummary>,
}

impl Rehearser {
    /// How much mail the preview will be made from and the newest of it, for the
    /// moment until it is there. `None` when the mail is gone.
    pub fn glance(&self, id: Option<MessageId>) -> Result<Option<Glance>, Fault> {
        let _way = self.affected.make_way();
        let since = Utc::now() - WINDOW;
        let triage = self.triage(self.examples.work.clone());
        let (who, is_newsletter, ids) = match id {
            Some(id) => {
                let Some(meant) = self.examples.one(&triage, id)? else {
                    return Ok(None);
                };
                let sender = meant.facts.sender.clone();
                let ids = self.examples.of(&target_of(&sender.party), since)?;
                (sender.name, newsletter_of(&meant).is_some(), ids)
            }
            None => (String::new(), true, self.examples.to_be_read(since)?),
        };
        let first = &ids[..ids.len().min(GLANCE)];
        Ok(Some(Glance {
            who,
            is_newsletter,
            count: ids.len(),
            newest: self.examples.store.rows_of(first)?,
        }))
    }
}
