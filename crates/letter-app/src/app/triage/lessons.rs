//! What the filter learns from a mark, and which mail stands elsewhere for it.

use letter_attention::{MessageKey, Place};
use letter_mail::MessageSummary;
use letter_spam::are_alike;

use super::{Fault, decisions::Decisions};

impl Decisions {
    /// One mark catches the campaign: mail with the same name or subject that
    /// waits already is judged again, and so is what stands under Spam when the
    /// mark is taken back.
    pub(super) fn judge_alike(&self, key: &MessageKey) -> Result<(), Fault> {
        let Some(id) = self.store.ids_of(key)?.first().copied() else {
            return Ok(());
        };
        let message = self.store.message(id)?;
        let marked = (message.from.name.as_str(), message.subject.as_str());
        let is_alike =
            |row: &MessageSummary| are_alike(marked, (row.from.name.as_str(), &row.subject));
        let place = if self.spam.is_like_marked(&message) {
            Place::Unclear
        } else {
            Place::Spam
        };
        self.repair.soon(self.repair.those_in(place, is_alike)?);
        Ok(())
    }
}
