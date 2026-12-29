use letter_accounts::AccountId;
use letter_core::{Address, PortError};

use crate::domain::person::{Correspondence, Person, PersonId, Suggestion};

/// The address book, on `work.db`.
///
/// Every address begins as a person of its own; people are joined only by hand.
pub trait People: Send + Sync {
    /// Learns from a message: the recipients of the user's own mail, and the
    /// sender of mail that no machine sent. Bulk mail and addresses that take
    /// no answers are left out here, not by the caller. The same message may
    /// come again and in any order.
    fn learn(&self, letter: &Correspondence<'_>) -> Result<(), PortError>;

    /// Addresses for what was typed so far, from the first letter on. Each word
    /// may begin the name or the address; accents do not matter, and a name in
    /// Cyrillic is found by its Latin spelling and the other way round. Domains
    /// count from the third letter or after an `@`. Those the user wrote to
    /// last from this account come first, then from any other, then those who
    /// only wrote to the user.
    fn complete(
        &self,
        typed: &str,
        account: &AccountId,
        limit: usize,
    ) -> Result<Vec<Suggestion>, PortError>;

    /// The number of somebody who was merged leads to the whole person.
    fn person(&self, id: PersonId) -> Result<Option<Person>, PortError>;

    fn person_of(&self, email: &str) -> Result<Option<Person>, PortError>;

    /// The name counts from now on, whatever name later mail brings.
    /// An empty one gives the choice back to the mail.
    fn rename(&self, id: PersonId, name: &str) -> Result<(), PortError>;

    /// Makes two people one, under the first.
    fn merge(&self, into: PersonId, other: PersonId) -> Result<(), PortError>;

    /// Takes back the `merge` with the same two: the other one stands alone
    /// again, under its old number, with its own name and all its addresses.
    /// Merges can be taken back in any order. Does nothing when that `merge`
    /// joined nobody or is undone already.
    fn undo_merge(&self, into: PersonId, other: PersonId) -> Result<(), PortError>;

    /// Makes the address a person of its own again.
    fn separate(&self, email: &str) -> Result<PersonId, PortError>;

    /// Leaves an address out of the completion until the user writes to it
    /// again. Reading old mail once more does not bring it back.
    fn forget(&self, address: &Address) -> Result<(), PortError>;

    /// Takes `forget` back.
    fn remember(&self, address: &Address) -> Result<(), PortError>;
}
