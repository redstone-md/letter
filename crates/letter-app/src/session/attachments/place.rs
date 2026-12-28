//! Asks where a file shall be saved.

use std::{
    io,
    path::{Path, PathBuf},
};

use gpui::{AppContext, Context, PathPromptOptions, Task};
use letter_core::AppPaths;

use super::{super::Session, files};

/// Where something is saved to.
pub enum Place {
    /// Over a file that the user agreed to replace.
    File(PathBuf),
    /// Next to files of the same name.
    Folder(PathBuf),
}

impl Place {
    /// Returns where it was written.
    pub fn write(&self, name: &str, data: &[u8]) -> io::Result<PathBuf> {
        match self {
            Self::File(path) => files::write_chosen(path, data).map(|()| path.clone()),
            Self::Folder(folder) => files::write_new(folder, name, data),
        }
    }

    /// For somebody who sees only the folder afterwards.
    pub fn path(&self) -> &Path {
        match self {
            Self::File(path) | Self::Folder(path) => path,
        }
    }
}

impl Session {
    /// The place for one file, or `None` when the user thought better of it.
    pub(super) fn ask_for_file(name: &str, cx: &Context<Self>) -> Task<Option<Place>> {
        let answer = cx.prompt_for_new_path(&AppPaths::downloads_dir(), Some(name));
        cx.background_spawn(async move {
            match answer.await {
                Ok(answer) => chosen(answer.map(|path| path.map(Place::File))),
                Err(_) => None,
            }
        })
    }

    /// The same for several files at once.
    pub(super) fn ask_for_folder(cx: &Context<Self>) -> Task<Option<Place>> {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.background_spawn(async move {
            match answer.await {
                Ok(answer) => chosen(answer.map(|paths| {
                    let folder = paths?.into_iter().next()?;
                    Some(Place::Folder(folder))
                })),
                Err(_) => None,
            }
        })
    }
}

/// Some desktops have no dialog for files. Then the downloads folder will do.
fn chosen(answer: anyhow::Result<Option<Place>>) -> Option<Place> {
    answer.unwrap_or_else(|error| {
        tracing::warn!(%error, "no file dialog, saving to downloads");
        Some(Place::Folder(AppPaths::downloads_dir()))
    })
}
