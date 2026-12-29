use chrono::{DateTime, Utc};
use letter_core::{AccountId, MessageKey, PortError};

use crate::model::{
    decision::Target,
    figure::Figure,
    history::{Observation, Recorded, SenderHistory, TextHistory},
    parties::Party,
    text::TextKey,
};

/// What earlier mail showed.
///
/// Every question names a moment and is answered with mail that arrived before
/// it, excluding that moment. So mail can be read in any order and lead to the
/// same places in the end.
pub trait History: Send + Sync {
    /// Learns from a message, once for each key.
    fn record(&self, observation: &Observation) -> Result<Recorded, PortError>;

    /// Joined domains of an organisation are counted together.
    fn party(&self, party: &Party, before: DateTime<Utc>) -> Result<SenderHistory, PortError>;

    /// One visible address, for relations to people.
    fn address(&self, address: &str, before: DateTime<Utc>) -> Result<SenderHistory, PortError>;

    fn text(&self, key: &TextKey, before: DateTime<Utc>) -> Result<Option<TextHistory>, PortError>;

    /// Texts of a party, the most frequent first, for comparing a changed one.
    fn texts_of(
        &self,
        party: &Party,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<TextHistory>, PortError>;

    /// The figures of the newest proven mails of a party that had any, one list
    /// for each mail.
    fn figures_of(
        &self,
        party: &Party,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<Vec<Figure>>, PortError>;

    /// Messages a target reaches, the newest first, for judging them again after
    /// a decision, its undo, a joined domain or a change of an organisation.
    /// `after` is the last key of the page before; a page that is shorter than
    /// `limit` is the last one.
    ///
    /// `None` when nothing leads from the target to its messages: a newsletter
    /// and an own object stand only inside the mail. For these the caller judges
    /// everything of the last 90 days again.
    fn messages_of(
        &self,
        target: &Target,
        after: Option<&MessageKey>,
        limit: usize,
    ) -> Result<Option<Vec<MessageKey>>, PortError>;

    /// The date back to which an account was read without a gap. Under 90 days
    /// new texts are grouped, and one proven mail is enough for a relation.
    fn read_back_to(&self, account: &AccountId) -> Result<Option<DateTime<Utc>>, PortError>;

    fn set_read_back_to(&self, account: &AccountId, date: DateTime<Utc>) -> Result<(), PortError>;
}
