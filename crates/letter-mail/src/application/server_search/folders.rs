//! Which folders are worth a question, and in which order.

use crate::{
    domain::{
        folder::FolderRole,
        query::{Chip, SearchQuery, SearchedFolder, Trait},
    },
    infrastructure::imap::RemoteFolder,
};

/// The folders that can hold what is looked for, the most likely first. Where
/// folders are labels, one of them holds the mail of all others.
pub(super) fn wanted(
    folders: Vec<RemoteFolder>,
    query: &SearchQuery,
    has_labels: bool,
) -> Vec<RemoteFolder> {
    let asked: Vec<&SearchedFolder> = query
        .chips
        .iter()
        .filter_map(|chip| match chip {
            Chip::In(folder) => Some(folder),
            _ => None,
        })
        .collect();
    let is_draft = query.chips.contains(&Chip::Is(Trait::Draft));
    let has_all = has_labels && folders.iter().any(|it| it.role == FolderRole::Archive);
    let mut wanted = folders;
    wanted.retain(|folder| {
        let is_asked = asked.iter().any(|asked| match asked {
            SearchedFolder::Role(role) => *role == folder.role,
            SearchedFolder::Named(name) => SearchedFolder::is_name(name, &folder.display_name),
        });
        let is_repeated = !matches!(
            folder.role,
            FolderRole::Archive | FolderRole::Spam | FolderRole::Trash
        );
        match (asked.is_empty(), is_draft) {
            (false, _) => is_asked,
            (true, true) => folder.role == FolderRole::Drafts,
            (true, false) => !(has_all && is_repeated),
        }
    });
    let order = |role| FolderRole::STANDARD.iter().position(|it| *it == role);
    wanted.sort_by_key(|folder| order(folder.role).unwrap_or(FolderRole::STANDARD.len()));
    wanted
}
