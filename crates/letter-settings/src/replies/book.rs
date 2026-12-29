use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use letter_core::{Loaded, StorageError, TomlFile};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::SavedReply;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ReplyDocument {
    #[serde(default)]
    replies: Vec<SavedReply>,
}

#[derive(Debug, Error)]
pub enum ReplyError {
    #[error("a saved reply needs a name")]
    Nameless,
    #[error("there is a saved reply with the name \"{0}\" already")]
    NameTaken(String),
    #[error("there is no saved reply with the name \"{0}\"")]
    Unknown(String),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// The saved replies in `replies.toml`, which people may edit by hand.
#[derive(Debug, Clone)]
pub struct ReplyBook {
    file: TomlFile<ReplyDocument>,
    /// Held from reading to writing, by every clone.
    writing: Arc<Mutex<()>>,
}

impl ReplyBook {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            file: TomlFile::new(path),
            writing: Arc::default(),
        }
    }

    /// In the order of their names. The error says why the file cannot be used
    /// when the replies come from the copy beside it.
    pub fn list(&self) -> Result<(Vec<SavedReply>, Option<StorageError>), StorageError> {
        let (document, fault) = self.read()?;
        let mut replies = document.replies;
        replies.sort_by_cached_key(|reply| reply.name.to_lowercase());
        Ok((replies, fault))
    }

    pub fn add(&self, reply: SavedReply) -> Result<(), ReplyError> {
        self.change(|replies| {
            replies.push(checked(reply, replies)?);
            Ok(())
        })
    }

    /// Replaces the reply with this name; it may get another one.
    pub fn replace(&self, name: &str, reply: SavedReply) -> Result<(), ReplyError> {
        self.change(|replies| {
            let index = position(replies, name)?;
            // Removed first, or it would stand in the way of its own name.
            replies.remove(index);
            let reply = checked(reply, replies)?;
            replies.insert(index, reply);
            Ok(())
        })
    }

    /// Returns the reply, so that undo can add it again.
    pub fn remove(&self, name: &str) -> Result<SavedReply, ReplyError> {
        self.change(|replies| Ok(replies.remove(position(replies, name)?)))
    }

    /// Changes many replies at once, or none of them. Returns them as they were
    /// before, so that the change can be taken back.
    pub fn change_all(
        &self,
        change: impl FnOnce(&mut Vec<SavedReply>),
    ) -> Result<Vec<SavedReply>, StorageError> {
        let _writing = self.lock();
        let mut document = self.read()?.0;
        let former = document.replies.clone();
        change(&mut document.replies);
        if document.replies != former {
            self.file.save(&document)?;
        }
        Ok(former)
    }

    /// Nothing is written when `change` fails.
    fn change<T>(
        &self,
        change: impl FnOnce(&mut Vec<SavedReply>) -> Result<T, ReplyError>,
    ) -> Result<T, ReplyError> {
        let _writing = self.lock();
        let mut document = self.read()?.0;
        let done = change(&mut document.replies)?;
        self.file.save(&document)?;
        Ok(done)
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self) -> Result<(ReplyDocument, Option<StorageError>), StorageError> {
        // An empty list is a list: the last reply may have been removed.
        Ok(match self.file.load_or_copy(|_| true)? {
            Loaded::File(document) => (document, None),
            Loaded::Copy(document, fault) => (document, Some(fault)),
        })
    }
}

fn checked(mut reply: SavedReply, others: &[SavedReply]) -> Result<SavedReply, ReplyError> {
    reply.name = reply.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if reply.name.is_empty() {
        return Err(ReplyError::Nameless);
    }
    if position(others, &reply.name).is_ok() {
        return Err(ReplyError::NameTaken(reply.name));
    }
    Ok(reply)
}

fn position(replies: &[SavedReply], name: &str) -> Result<usize, ReplyError> {
    let wanted = name.trim().to_lowercase();
    let mut names = replies.iter().map(|reply| reply.name.trim().to_lowercase());
    names
        .position(|name| name == wanted)
        .ok_or_else(|| ReplyError::Unknown(name.to_owned()))
}
