//! Uploading one draft, and what is written down about it.

use chrono::{DateTime, Utc};
use letter_accounts::Account;

use super::{Drafts, folder::DraftsFolder};
use crate::{
    domain::{
        draft::Draft,
        error::MailError,
        health::FailureKind,
        stored_draft::{DraftCopies, DraftId, DraftNews, ServerCopy},
    },
    infrastructure::{composing::DraftVersion, imap::Place},
};

impl Drafts {
    pub(super) async fn upload(
        &self,
        folder: &mut DraftsFolder,
        account: &Account,
        id: DraftId,
    ) -> Result<(), MailError> {
        // Read again: the user may have gone on, or thrown it away.
        let draft = self.stored(move |drafts| drafts.draft(id)).await?;
        let Some(draft) = draft.filter(|draft| draft.discarded_at.is_none()) else {
            return Ok(());
        };
        // An upload whose answer was lost may have been found by now.
        let is_there = draft.uploaded_at.is_some_and(|at| at >= draft.changed_at);
        if draft.account != account.id || is_there {
            return Ok(());
        }
        let changed_at = draft.changed_at;
        let attempt = self.attempt(folder, account, id, changed_at, draft.content);
        let reason = match attempt.await {
            Ok(()) => return Ok(()),
            Err(
                MailError::Refused(reason)
                | MailError::InvalidDraft(reason)
                | MailError::Busy {
                    kind: FailureKind::MailboxFull,
                    reason,
                },
            ) => reason,
            Err(error) => return Err(error),
        };
        let mut memory = self.memory();
        memory.refused.insert(id, changed_at);
        memory.news.push(DraftNews::Refused { draft: id, reason });
        Ok(())
    }

    async fn attempt(
        &self,
        folder: &mut DraftsFolder,
        account: &Account,
        id: DraftId,
        changed_at: DateTime<Utc>,
        content: Draft,
    ) -> Result<(), MailError> {
        let name = folder.name().await?;
        let version = DraftVersion::of(account, content)?;
        let copy = ServerCopy {
            account: account.id.clone(),
            rfc_id: version.rfc_id,
            folder: name,
            place: None,
            changed_at,
            digest: version.digest,
        };
        self.note(id, copy.clone(), None).await?;
        let place = match folder.upload(&copy.folder, &version.raw).await {
            Ok(Some(place)) => Some(place),
            Ok(None) => folder.find(&copy).await?,
            Err(error) => {
                // After a refusal there is nothing to look for. A busy server
                // may have said goodbye after it took the draft.
                if matches!(error, MailError::Refused(_)) {
                    self.forget_copy(&copy).await?;
                }
                return Err(error);
            }
        };
        match place {
            Some(place) => self.note(id, copy, Some(place)).await,
            None => Err(MailError::Refused("the uploaded draft is not there".into())),
        }
    }

    /// Copies on the server of this account, out of those that `choose` takes
    /// from each draft.
    pub(super) async fn copies_in(
        &self,
        account: &Account,
        choose: impl Fn(&DraftCopies) -> Vec<ServerCopy>,
    ) -> Result<Vec<(DraftCopies, ServerCopy)>, MailError> {
        let drafts = self.stored(|drafts| drafts.copies()).await?;
        let mut found = Vec::new();
        for draft in drafts {
            for copy in choose(&draft) {
                if copy.account == account.id {
                    found.push((draft.clone(), copy));
                }
            }
        }
        Ok(found)
    }

    pub(super) async fn note(
        &self,
        id: DraftId,
        copy: ServerCopy,
        place: Option<Place>,
    ) -> Result<(), MailError> {
        let copy = ServerCopy { place, ..copy };
        self.stored(move |drafts| drafts.save_copy(id, &copy)).await
    }

    pub(super) async fn forget_copy(&self, copy: &ServerCopy) -> Result<(), MailError> {
        let (account, rfc_id) = (copy.account.clone(), copy.rfc_id.clone());
        self.stored(move |drafts| drafts.remove_copy(&account, &rfc_id))
            .await
    }
}
