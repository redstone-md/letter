//! Unfinished mail: saved here at once, copied to the Drafts folder of the
//! server when nobody types, and never lost on the way.

mod folder;
mod listing;
mod plan;
mod rounds;
mod uploads;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{MessageKey, PortError};

use super::{off_thread::off_thread, ports::drafts::DraftStore};
use crate::{
    domain::{
        draft::{Draft, DraftFile},
        error::MailError,
        stored_draft::{DraftId, DraftNews, StoredDraft},
    },
    infrastructure::{imap::Patience, storage::MailStore},
};

/// The drafts of all accounts. The program has one of it: it knows which of
/// them are open in an editor.
///
/// Everything but `run` and `adopt` answers without the network. These methods
/// block for the time of a query.
pub struct Drafts {
    mail: Arc<MailStore>,
    drafts: Arc<dyn DraftStore>,
    patience: Patience,
    memory: Mutex<Memory>,
    /// Two rounds at once would upload one version twice.
    turn: tokio::sync::Mutex<()>,
}

/// What need not outlive the program.
#[derive(Default)]
struct Memory {
    /// In an editor, so more changes may come.
    open: HashSet<DraftId>,
    /// `changed_at` of versions that a server refused. The next change is
    /// tried again.
    refused: HashMap<DraftId, DateTime<Utc>>,
    /// Accounts whose server cannot replace a draft.
    keeping_none: HashSet<AccountId>,
    /// When the copies of an account were last compared with the server.
    compared: HashMap<AccountId, DateTime<Utc>>,
    /// Message-IDs of copies that Letter began to remove. When the answer is
    /// lost, nobody else is to blame that they are gone.
    removing: HashSet<String>,
    /// Not told yet, because the round that found it out was interrupted.
    news: Vec<DraftNews>,
}

impl Drafts {
    pub fn new(mail: Arc<MailStore>, drafts: Arc<dyn DraftStore>) -> Self {
        Self::with_patience(mail, drafts, Patience::default())
    }

    pub fn with_patience(
        mail: Arc<MailStore>,
        drafts: Arc<dyn DraftStore>,
        patience: Patience,
    ) -> Self {
        Self {
            mail,
            drafts,
            patience,
            memory: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
        }
    }

    /// Stores a new draft, which is open from now on. `answers` is the message
    /// it answers or forwards.
    pub fn create(
        &self,
        at: DateTime<Utc>,
        account: &AccountId,
        answers: Option<&MessageKey>,
        draft: &Draft,
    ) -> Result<DraftId, PortError> {
        let id = self.drafts.create(at, account, answers, draft)?;
        self.memory().open.insert(id);
        Ok(id)
    }

    /// The draft for an editor. `None` when it was sent or thrown away.
    pub fn open(&self, id: DraftId) -> Result<Option<StoredDraft>, PortError> {
        let draft = self.drafts.draft(id)?;
        let draft = draft.filter(|draft| draft.discarded_at.is_none());
        if draft.is_some() {
            self.memory().open.insert(id);
        }
        Ok(draft)
    }

    /// The draft that answers this message already.
    pub fn answering(&self, message: &MessageKey) -> Result<Option<DraftId>, PortError> {
        self.drafts.answering(message)
    }

    /// Writes down everything but the files. Call it two seconds after a change
    /// and before the editor closes; without a change it does nothing.
    pub fn save(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        account: &AccountId,
        draft: &Draft,
    ) -> Result<(), PortError> {
        self.drafts.save(id, at, account, draft)
    }

    /// Writes down the files, as `Draft::take_files` gives them, when they
    /// change.
    pub fn save_files(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        files: &[DraftFile],
    ) -> Result<(), PortError> {
        self.drafts.save_files(id, at, files)
    }

    /// The editor is gone, so the next round uploads the draft without waiting.
    pub fn close(&self, id: DraftId) {
        self.memory().open.remove(&id);
    }

    /// Whether an editor has it.
    pub fn is_open(&self, id: DraftId) -> bool {
        self.memory().open.contains(&id)
    }

    /// The draft was sent or thrown away. Its copies leave the server a minute
    /// later, and until the next day `restore` brings it back.
    pub fn discard(&self, id: DraftId, at: DateTime<Utc>) -> Result<(), PortError> {
        self.drafts.discard(id, at)?;
        self.close(id);
        Ok(())
    }

    /// Undoes `discard`. False when the draft is gone.
    pub fn restore(&self, id: DraftId) -> Result<bool, PortError> {
        self.drafts.restore(id)
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Uses the draft store on a blocking worker.
    async fn stored<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn DraftStore) -> Result<T, PortError> + Send + 'static,
    ) -> Result<T, MailError> {
        let drafts = self.drafts.clone();
        Ok(off_thread(move || work(drafts.as_ref())).await??)
    }
}
