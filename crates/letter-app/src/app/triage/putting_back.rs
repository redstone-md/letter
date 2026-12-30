//! Kept mail comes back when `mail.db` was built anew.
//!
//! The servers fill it again, but not with what they have deleted since. Such
//! mail exists in `work.db` alone, and its case would stand there without it.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{CaseState, KeptCopies, Ledger, MessageKey};
use letter_mail::{FolderCoverage, FolderRole, MimeParser, ReadStage};

use super::{
    Caretaker, Desk, DeskEvent, Fault,
    kept::{Keeper, SETTLED_STAYS},
    walks::Walk,
};

impl Keeper {
    /// Puts back what `mail.db` lacks: everything undecided in a new file, and
    /// the mail of open cases at any time. Returns how many mails came back.
    pub fn put_back(&self, accounts: &[AccountId]) -> Result<usize, Fault> {
        let is_new = self.store.lacks_kept_mail()?;
        let mut keys = if is_new {
            self.work.undecided_copies()?
        } else {
            Vec::new()
        };
        for state in [CaseState::NeedsMe, CaseState::Later] {
            let cases = self.work.cases(state, DateTime::UNIX_EPOCH)?.into_iter();
            keys.extend(cases.flat_map(|case| case.messages));
        }
        let mut count = 0;
        for key in keys {
            // The mail of a removed account does not come back.
            if accounts.contains(key.account()) && self.store.ids_of(&key)?.is_empty() {
                count += usize::from(self.put_one_back(&key)?);
            }
        }
        if is_new {
            self.store.has_kept_mail()?;
        }
        Ok(count)
    }

    fn put_one_back(&self, key: &MessageKey) -> Result<bool, Fault> {
        let Some(copy) = self.work.copy(key)? else {
            return Ok(false);
        };
        let stage = if copy.is_complete {
            ReadStage::Complete
        } else {
            ReadStage::Cut
        };
        let Some(message) = MimeParser.parse(&copy.source, None, stage) else {
            tracing::warn!("a kept mail cannot be read");
            return Ok(false);
        };
        Ok(self.store.put_back(key, &message, stage)?)
    }

    /// A mail that was read and then deleted elsewhere is settled without
    /// anybody saying so. Its copy goes like that of all settled mail, or it
    /// would come back one day.
    pub fn release_settled(&self, now: DateTime<Utc>) -> Result<(), Fault> {
        if self.store.lacks_kept_mail()? {
            return Ok(());
        }
        for key in self.work.undecided_copies()? {
            let case = self.work.case_of(&key)?;
            let is_open = case.is_some_and(|case| case.state != CaseState::Done);
            if !is_open && self.store.ids_of(&key)?.is_empty() {
                self.work.release_at(&key, now + SETTLED_STAYS)?;
            }
        }
        Ok(())
    }
}

impl Desk {
    /// Once a mailbox is read to its end, what was put back and did not turn
    /// up is gone from the server.
    pub(super) fn confirm_losses(&self, account: &AccountId) -> Result<bool, Fault> {
        let folders = self.store.folders(Some(account))?.into_iter();
        let folders = folders.filter(|folder| folder.role != FolderRole::Drafts);
        let folders: HashSet<_> = folders.map(|folder| folder.id).collect();
        let is_read = |it: &FolderCoverage| {
            it.remote.uid_next > 0 && it.local >= it.remote.total || !folders.contains(&it.folder)
        };
        let coverage = self.store.coverage(account)?;
        Ok(coverage.iter().all(is_read) && self.store.confirm_losses(account)? > 0)
    }
}

impl Caretaker {
    /// Runs before anything is read from the servers' copies: at the start,
    /// after damage and after going back.
    pub(super) async fn put_back_kept(&mut self) {
        let accounts = self.crew.accounts.clone();
        let count = self.crew.blocking(move |desk| {
            let accounts: Vec<_> = accounts.list()?.into_iter().map(|it| it.id).collect();
            desk.intake.keeper().put_back(&accounts)
        });
        if let Some(count) = count.await.filter(|count| *count > 0) {
            tracing::info!(count, "kept mail came back into the local mail");
            self.walks.begin([Walk::Waiting]);
            self.crew.tell(DeskEvent::Changed);
        }
    }
}
