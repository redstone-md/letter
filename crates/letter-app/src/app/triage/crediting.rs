//! Gives senders the credit for mail that was read before the names of the
//! servers were known. Until then sixty genuine notices count for nothing, and
//! the ticket of a provider of many years is that of a stranger.

use chrono::Utc;
use letter_accounts::AccountId;
use letter_attention::{MessageKey, SignalLog};
use letter_mail::MailError;

use super::{Desk, Fault, repair::Repair};

/// The note that an account still waits for this. It outlives the program.
const UNCREDITED: &str = "history/credit/";

impl Desk {
    pub(super) fn note_uncredited<'a>(
        &self,
        accounts: impl Iterator<Item = &'a AccountId>,
    ) -> Result<(), Fault> {
        let now = Utc::now();
        let notes: Vec<_> = accounts
            .map(|id| (format!("{UNCREDITED}{id}"), now))
            .collect();
        if !notes.is_empty() {
            self.work.note(&notes)?;
        }
        Ok(())
    }

    /// Goes on with what a program that ended did not finish.
    pub(super) fn credit_the_rest(&self) -> Result<(), Fault> {
        self.settle_the_rest()?;
        for name in self.work.signals()?.into_keys() {
            if let Some(id) = name.strip_prefix(UNCREDITED) {
                self.credit(&AccountId::from_address(id))?;
            }
        }
        Ok(())
    }

    /// Whoever asks for something comes first: his mail is learnt again now, so
    /// that the demands are judged with a complete history. The other mail of
    /// the last months follows when there is time.
    pub(super) fn credit(&self, account: &AccountId) -> Result<(), Fault> {
        let asking = self.repair.asking(account)?;
        for key in self.work.unproven_beside(account, &asking)? {
            if self.affected.is_hurried() {
                return Ok(());
            }
            self.learn_again(&key)?;
        }
        self.repair.doubt(account)?;
        let since = Utc::now() - Repair::RULES_REACH;
        self.affected
            .hold(self.work.unproven_since(account, since)?);
        Ok(())
    }

    /// Nothing waits any more, so every sender has his credit.
    pub(super) fn all_credited(&self) -> Result<(), Fault> {
        self.all_settled()?;
        let notes = self.work.signals()?.into_keys();
        let notes: Vec<_> = notes.filter(|name| name.starts_with(UNCREDITED)).collect();
        if !notes.is_empty() {
            self.work.forget(&notes)?;
        }
        Ok(())
    }

    fn learn_again(&self, key: &MessageKey) -> Result<(), Fault> {
        for id in self.store.ids_of(key)? {
            match self.store.pending(id) {
                Ok(message) => self.affected.hold(self.intake.learn(&message)?),
                Err(MailError::MessageNotFound(_)) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}
