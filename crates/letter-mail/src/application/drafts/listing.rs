//! The Drafts list, and drafts that another program put into it.

use chrono::{DateTime, Utc};
use letter_accounts::{Account, Credential};

use super::Drafts;
use crate::{
    application::{downloads::Downloads, off_thread::with_store},
    domain::{
        error::MailError,
        folder::FolderRole,
        message::{Message, MessageId},
        scope::MailScope,
        stored_draft::{DraftCopies, DraftId, ListedDraft, ServerCopy},
    },
    infrastructure::{composing::version_digest, parsing::FoundDraft},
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
        for found in self.mail.list(&folders, limit)? {
            let is_ours = !copies.is_empty()
                && self
                    .owner(&copies, &self.mail.message(found.id)?)?
                    .is_some();
            if !is_ours {
                list.push(ListedDraft::Elsewhere(found));
            }
        }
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
        if let Some(draft) = self.owner(&copies, &self.mail.message(id)?)? {
            return self.brought_back(draft).await;
        }
        let downloads = Downloads::with_patience(self.mail.clone(), self.patience);
        let raw = downloads.source(account, credential, id).await?;
        let found = FoundDraft::read(account, &raw)
            .ok_or_else(|| MailError::InvalidDraft("it cannot be read".into()))?;
        // Read after the download, which may have learned of a new numbering.
        let (message, copy, answers) = with_store(&self.mail, {
            let digest = version_digest(&raw);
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
        let same = copies.iter().find(|draft| {
            draft.copies.iter().any(|known| {
                known.account == copy.account
                    && known.rfc_id == copy.rfc_id
                    && known.digest == copy.digest
            })
        });
        if let Some(draft) = same {
            self.note(draft.draft, copy.clone(), copy.place).await?;
            return self.brought_back(draft.draft).await;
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

    /// The draft that this message is an uploaded version of.
    fn owner(
        &self,
        copies: &[DraftCopies],
        message: &Message,
    ) -> Result<Option<DraftId>, MailError> {
        let Some(folder) = self.mail.folder(message.folder)? else {
            return Ok(None);
        };
        let validity = self.mail.uid_validity(folder.id)?;
        let is_this = |copy: &ServerCopy| {
            let is_in = copy.account == message.account && copy.folder == folder.remote_name;
            is_in
                && match copy.place {
                    Some((numbering, uid)) if numbering == validity => {
                        message.state.uid == Some(uid)
                    }
                    // Until its number is known, the Message-ID has to do.
                    _ => copy.rfc_id == message.rfc_id,
                }
        };
        let owner = copies.iter().find(|draft| draft.copies.iter().any(is_this));
        Ok(owner.map(|draft| draft.draft))
    }
}
