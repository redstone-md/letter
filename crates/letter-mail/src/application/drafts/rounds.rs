//! Bringing the server's copies up to date.

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, Credential};

use super::{
    Drafts,
    folder::DraftsFolder,
    plan::{Plan, UNDO_TIME},
};
use crate::{
    application::sync::faults::is_local,
    domain::{
        error::MailError,
        stored_draft::{DraftNews, DraftReport},
    },
};

/// A discarded draft can be brought back so long.
const KEPT_TIME: TimeDelta = TimeDelta::days(1);
/// Copies of an account that never answers again are given up.
const ABANDONED_AFTER: TimeDelta = TimeDelta::days(60);

impl Drafts {
    /// Uploads what is due for one account, removes former versions and those of
    /// discarded drafts, and says when to come again. Call it after `close` and
    /// `discard`, after each synchronisation, and at the moment it names.
    ///
    /// An interrupted round loses nothing: every upload is written down before
    /// it begins, and the next round finds out what became of it.
    pub async fn run(
        &self,
        account: &Account,
        credential: &Credential,
        now: DateTime<Utc>,
    ) -> Result<DraftReport, MailError> {
        let _turn = self.turn.lock().await;
        self.stored(move |drafts| drafts.clean_up(now - KEPT_TIME, now - ABANDONED_AFTER))
            .await?;
        let plan = self.plan(account, now).await?;
        if !plan.due.is_empty() || plan.has_duties || plan.is_to_compare {
            let mail = self.mail.clone();
            let mut folder = DraftsFolder::open(account, credential, self.patience, mail).await?;
            let done = self.work(&mut folder, account, &plan, now).await;
            folder.close().await;
            done?;
        }
        Ok(DraftReport {
            news: std::mem::take(&mut self.memory().news),
            has_uploaded: !plan.due.is_empty(),
            next: plan.next,
        })
    }

    async fn work(
        &self,
        folder: &mut DraftsFolder,
        account: &Account,
        plan: &Plan,
        now: DateTime<Utc>,
    ) -> Result<(), MailError> {
        self.confirm(folder, account).await?;
        if folder.can_replace() {
            for draft in &plan.due {
                self.upload(folder, account, draft.id).await?;
            }
        } else if !plan.due.is_empty() {
            let mut memory = self.memory();
            if memory.keeping_none.insert(account.id.clone()) {
                let news = DraftNews::AccountKeepsNone(account.id.clone());
                memory.news.push(news);
            }
        }
        self.remove_outdated(folder, account, now).await?;
        if plan.is_to_compare {
            self.compare(folder, account).await?;
            self.memory().compared.insert(account.id.clone(), now);
        }
        Ok(())
    }

    /// Finds out what became of uploads whose answer never came.
    async fn confirm(&self, folder: &mut DraftsFolder, account: &Account) -> Result<(), MailError> {
        for (draft, copy) in self
            .copies_in(account, |draft| draft.copies.clone())
            .await?
        {
            if copy.place.is_some() {
                continue;
            }
            match unless_refused(folder.find(&copy).await)? {
                Some(Some(place)) => self.note(draft.draft, copy, Some(place)).await?,
                Some(None) => self.forget_copy(&copy).await?,
                None => {}
            }
        }
        Ok(())
    }

    async fn remove_outdated(
        &self,
        folder: &mut DraftsFolder,
        account: &Account,
        now: DateTime<Utc>,
    ) -> Result<(), MailError> {
        let outdated = self.copies_in(account, move |draft| {
            draft.outdated(now - UNDO_TIME).to_vec()
        });
        for (draft, copy) in outdated.await? {
            let is_first = self.memory().removing.insert(copy.rfc_id.clone());
            let Some(was_there) = unless_refused(folder.remove(&copy).await)? else {
                continue;
            };
            self.forget_copy(&copy).await?;
            self.memory().removing.remove(&copy.rfc_id);
            if !was_there && is_first && draft.discarded_at.is_none() {
                self.memory().news.push(DraftNews::CopyGone(draft.draft));
            }
        }
        Ok(())
    }

    /// Notices copies that other programs replaced or removed.
    async fn compare(&self, folder: &mut DraftsFolder, account: &Account) -> Result<(), MailError> {
        for (draft, copy) in self
            .copies_in(account, |draft| draft.copies.clone())
            .await?
        {
            match unless_refused(folder.find(&copy).await)? {
                Some(None) => {
                    self.forget_copy(&copy).await?;
                    if draft.discarded_at.is_none() {
                        self.memory().news.push(DraftNews::CopyGone(draft.draft));
                    }
                }
                Some(place) if place != copy.place => self.note(draft.draft, copy, place).await?,
                _ => {}
            }
        }
        Ok(())
    }
}

/// `None` for a command that was refused: the copy stays noted, and the next
/// round tries again.
fn unless_refused<T>(result: Result<T, MailError>) -> Result<Option<T>, MailError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if is_local(&error) => {
            tracing::warn!(%error, "a copy of a draft could not be looked at");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
