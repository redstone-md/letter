//! The Drafts list, and drafts that another program put into it.

use std::collections::{HashMap, hash_map::Entry};

use chrono::{DateTime, Utc};
use letter_accounts::{Account, AccountId, Credential};

use super::Drafts;
use crate::{
    application::{
        downloads::Downloads,
        off_thread::{off_thread, with_store},
    },
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::{MessageId, MessageSummary},
        scope::MailScope,
        stored_draft::{DraftCopies, DraftId, ListedDraft, ServerCopy},
    },
    infrastructure::{composing::version_digest, parsing::FoundDraft, storage::MailStore},
};

impl Drafts {
    /// The drafts of all accounts, the one changed last first: those written
    /// here, and at most `limit` from the Drafts folders. Copies of our own
    /// drafts are left out.
    pub fn list(&self, limit: usize) -> Result<Vec<ListedDraft>, MailError> {
        let here = self.drafts.drafts()?;
        let mut list: Vec<_> = here.into_iter().map(ListedDraft::Here).collect();
        let copies = self.drafts.copies()?;
        let folders = MailScope::Role {
            account: None,
            role: FolderRole::Drafts,
        };
        let mut known = HashMap::new();
        let mut elsewhere = Vec::new();
        for found in self.mail.list(&folders, limit)? {
            match self.owner_of(&copies, &found, &mut known) {
                Ok(Some(_)) => {}
                Ok(None) => elsewhere.push(found),
                // A synchronisation took it away meanwhile.
                Err(MailError::MessageNotFound(_) | MailError::FolderNotFound(_)) => {}
                Err(error) => return Err(error),
            }
        }
        let ids: Vec<_> = elsewhere.iter().map(|found| found.id).collect();
        let mut recipients = self.mail.recipients_of(&ids)?;
        list.extend(elsewhere.into_iter().map(|found| {
            let to = recipients.remove(&found.id).unwrap_or_default();
            ListedDraft::Elsewhere(found, to)
        }));
        list.sort_by_key(|draft| std::cmp::Reverse(draft.changed_at()));
        Ok(list)
    }

    /// Opens a draft that another program saved. From now on it is one of ours,
    /// and the next upload replaces the copy it came from. A second call
    /// returns the same draft.
    pub async fn adopt(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
        now: DateTime<Utc>,
    ) -> Result<DraftId, MailError> {
        let _turn = self.turn.lock().await;
        let draft = self.take_over(account, credential, id, now).await?;
        self.memory().open.insert(draft);
        Ok(draft)
    }

    async fn take_over(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
        now: DateTime<Utc>,
    ) -> Result<DraftId, MailError> {
        let copies = self.stored(|drafts| drafts.copies()).await?;
        let (copies, owner) = with_store(&self.mail, move |store| {
            let message = store.message(id)?;
            let folder = FolderNow::of(store, message.folder)?;
            let owner = folder.owner(&copies, message.state.uid, || Ok(message.rfc_id))?;
            Ok((copies, owner))
        })
        .await?;
        if let Some(draft) = owner {
            return self.brought_back(draft).await;
        }
        let downloads = Downloads::with_patience(self.mail.clone(), self.patience);
        let raw = downloads.source(account, credential, id).await?;
        let owner = account.clone();
        let read = off_thread(move || (FoundDraft::read(&owner, &raw), version_digest(&raw)));
        let (found, digest) = read.await?;
        let found = found.ok_or_else(|| MailError::InvalidDraft("it cannot be read".into()))?;
        // Read after the download, which may have learned of a new numbering.
        let (message, copy, answers) = with_store(&self.mail, {
            let parent = found.content.in_reply_to.clone();
            move |store| {
                let message = store.message(id)?;
                let folder = store.folder(message.folder)?;
                let folder = folder.ok_or(MailError::MessageNotFound(id.0))?;
                let validity = store.uid_validity(folder.id)?;
                let copy = ServerCopy {
                    account: message.account.clone(),
                    rfc_id: message.rfc_id.clone(),
                    folder: folder.remote_name,
                    place: message.state.uid.map(|uid| (validity, uid)),
                    changed_at: message.sent_at.min(now),
                    digest,
                };
                let thread = store.thread(&message.account, &message.thread_key)?;
                let answers = thread
                    .into_iter()
                    .find(|earlier| Some(&earlier.rfc_id) == parent.as_ref())
                    .map(|earlier| earlier.key);
                Ok((message, copy, answers))
            }
        })
        .await?;
        // Our own version that was moved away and back has another number.
        let versions = copies
            .iter()
            .flat_map(|draft| draft.copies.iter().map(|known| (draft.draft, known)));
        let same = versions.into_iter().find(|(_, known)| {
            known.account == copy.account
                && known.rfc_id == copy.rfc_id
                && known.digest == copy.digest
        });
        if let Some((draft, known)) = same {
            // Its moment stays: a later one would hide a change from the next
            // upload.
            let known = ServerCopy {
                folder: copy.folder,
                ..known.clone()
            };
            self.note(draft, known, copy.place).await?;
            return self.brought_back(draft).await;
        }
        // What cannot be taken over completely stays there as well.
        let is_replaceable = found.is_whole && copy.place.is_some();
        self.stored(move |drafts| {
            drafts.adopt(
                copy.changed_at,
                &message.account,
                answers.as_ref(),
                &found.content,
                is_replaceable.then_some(&copy),
            )
        })
        .await
    }

    /// Whoever opens a copy of a draft that was thrown away wants it back.
    async fn brought_back(&self, id: DraftId) -> Result<DraftId, MailError> {
        self.stored(move |drafts| drafts.restore(id)).await?;
        Ok(id)
    }

    /// `owner` for one of many messages, whose folders are looked up once.
    fn owner_of(
        &self,
        copies: &[DraftCopies],
        found: &MessageSummary,
        folders: &mut HashMap<FolderId, FolderNow>,
    ) -> Result<Option<DraftId>, MailError> {
        let folder = match folders.entry(found.folder) {
            Entry::Occupied(folder) => folder.into_mut(),
            Entry::Vacant(place) => place.insert(FolderNow::of(&self.mail, found.folder)?),
        };
        let rfc_id = || Ok(self.mail.message(found.id)?.rfc_id);
        folder.owner(copies, found.state.uid, rfc_id)
    }
}

/// A folder as it was read last.
struct FolderNow {
    account: AccountId,
    remote_name: String,
    numbering: u32,
}

impl FolderNow {
    fn of(store: &MailStore, id: FolderId) -> Result<Self, MailError> {
        let folder = store
            .folder(id)?
            .ok_or(MailError::FolderNotFound(FolderRole::Drafts))?;
        Ok(Self {
            numbering: store.uid_validity(id)?,
            account: folder.account,
            remote_name: folder.remote_name,
        })
    }

    /// The draft that a message of this folder is an uploaded version of. Its
    /// Message-ID is asked for only when its number does not tell.
    fn owner(
        &self,
        copies: &[DraftCopies],
        uid: Option<u32>,
        rfc_id: impl FnOnce() -> Result<String, MailError>,
    ) -> Result<Option<DraftId>, MailError> {
        let mut unnumbered = Vec::new();
        for draft in copies {
            for copy in &draft.copies {
                if copy.account != self.account || copy.folder != self.remote_name {
                    continue;
                }
                match copy.place {
                    Some((numbering, known)) if numbering == self.numbering => {
                        if uid == Some(known) {
                            return Ok(Some(draft.draft));
                        }
                    }
                    _ => unnumbered.push((draft.draft, &copy.rfc_id)),
                }
            }
        }
        if unnumbered.is_empty() {
            return Ok(None);
        }
        // Until the number is known, the Message-ID has to do.
        let rfc_id = rfc_id()?;
        let owner = unnumbered.into_iter().find(|(_, known)| **known == rfc_id);
        Ok(owner.map(|(draft, _)| draft))
    }
}
