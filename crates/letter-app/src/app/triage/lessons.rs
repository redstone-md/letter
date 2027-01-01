//! What the filter learns from a mark, and which mail stands elsewhere for it.

use letter_attention::{MessageKey, Place};
use letter_mail::{Message, MessageSummary};
use letter_spam::{Verdict, are_alike};

use super::{Fault, decisions::Decisions};

/// Rows of a place that are compared, the newest ones.
const LOOKED_THROUGH: usize = 2000;

impl Decisions {
    /// One mark catches the campaign: mail with the same name or subject that
    /// waits already is judged again.
    pub(super) fn learn(&self, message: &Message, verdict: Verdict) -> Result<(), Fault> {
        self.spam.learn(message, verdict)?;
        self.judge_alike(message)
    }

    /// Takes one `learn` back.
    pub(super) fn forget(&self, message: &Message, verdict: Verdict) -> Result<(), Fault> {
        self.spam.forget(message, verdict)?;
        self.judge_alike(message)
    }

    fn judge_alike(&self, message: &Message) -> Result<(), Fault> {
        let marked = (message.from.name.as_str(), message.subject.as_str());
        let is_alike =
            |row: &MessageSummary| are_alike(marked, (row.from.name.as_str(), &row.subject));
        let mut keys: Vec<MessageKey> = Vec::new();
        for place in [Place::Unclear, Place::Spam] {
            let rows = self.repair.newest_in(place, LOOKED_THROUGH)?;
            keys.extend(rows.into_iter().filter(is_alike).map(|row| row.key));
        }
        self.repair.soon(keys);
        Ok(())
    }
}
