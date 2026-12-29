//! How a letter is written down. Everything here blocks.

use std::{
    fs,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::Utc;
use letter_accounts::AccountId;
use letter_mail::{DraftFile, DraftFileRole, DraftId};
use rust_i18n::t;

use super::letter::{Letter, LetterFile};
use crate::app::dispatch::Dispatch;

/// The place of one letter among the stored drafts, empty until it is saved for
/// the first time. Only acts on the line fill it, so each finds what the one
/// before it did.
#[derive(Debug, Clone, Default)]
pub struct Slot(Arc<Mutex<Stored>>);

#[derive(Debug, Default)]
struct Stored {
    id: Option<DraftId>,
    /// As they were saved last.
    files: Vec<LetterFile>,
}

impl Slot {
    /// Of a draft that is open and saved like this.
    pub fn of(id: DraftId, files: Vec<LetterFile>) -> Self {
        let id = Some(id);
        Self(Arc::new(Mutex::new(Stored { id, files })))
    }

    pub fn id(&self) -> Option<DraftId> {
        self.stored().id
    }

    /// Whether both are the place of one letter.
    pub(super) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn stored(&self) -> MutexGuard<'_, Stored> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn save(&self, dispatch: &Dispatch, letter: &Letter) -> anyhow::Result<DraftId> {
        let mut stored = self.stored();
        let (now, drafts) = (Utc::now(), &dispatch.drafts);
        let id = match stored.id {
            Some(id) => {
                drafts.save(id, now, &letter.account, &letter.draft)?;
                id
            }
            None => {
                let answers = letter.answers.as_ref();
                drafts.create(now, &letter.account, answers, &letter.draft)?
            }
        };
        stored.id = Some(id);
        if stored.files != letter.files {
            drafts.save_files(id, now, &read(&letter.files)?)?;
            stored.files.clone_from(&letter.files);
        }
        Ok(id)
    }

    /// Ends the work on a letter: it is kept, or dropped when nothing is in it.
    /// Returns the account whose server has to hear of it.
    pub(super) fn leave(
        &self,
        dispatch: &Dispatch,
        letter: &Letter,
    ) -> anyhow::Result<Option<AccountId>> {
        if !letter.is_blank() {
            let id = self.save(dispatch, letter)?;
            dispatch.drafts.close(id);
        } else if let Some(id) = self.id() {
            dispatch.drafts.discard(id, Utc::now())?;
        } else {
            return Ok(None);
        }
        Ok(Some(letter.account.clone()))
    }
}

fn read(files: &[LetterFile]) -> anyhow::Result<Vec<DraftFile>> {
    let read = |file: &LetterFile| match file {
        LetterFile::Kept(file) => Ok(file.as_ref().clone()),
        LetterFile::OnDisk(path) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let data = fs::read(path).map_err(|error| {
                anyhow::anyhow!(t!("error.file", name = name, reason = error).into_owned())
            })?;
            Ok(DraftFile {
                role: DraftFileRole::Attached,
                name: name.into_owned(),
                data,
            })
        }
    };
    files.iter().map(read).collect()
}
