//! Tells Windows the name and the picture of Letter, so that a notification
//! shows them. The setup makes a shortcut that says the same; a Letter without
//! setup has only this.

use std::{fs, io, path::PathBuf};

use letter_core::AppPaths;

use super::{APP_ID, APP_NAME};

const PICTURE: &[u8] = include_bytes!("../../../windows/letter.png");

pub(super) fn register() {
    let picture = picture().inspect_err(|error| {
        tracing::warn!(%error, "notifications have no picture");
    });
    let named = windows_registry::CURRENT_USER
        .create(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))
        .and_then(|key| {
            key.set_string("DisplayName", APP_NAME)?;
            match picture {
                Ok(path) => key.set_string("IconUri", path.to_string_lossy()),
                Err(_) => Ok(()),
            }
        });
    if let Err(error) = named {
        tracing::warn!(%error, "Windows does not know the name of Letter");
    }
}

/// Windows wants a file. It is written again when another version has another
/// picture.
fn picture() -> io::Result<PathBuf> {
    let paths = AppPaths::discover().map_err(io::Error::other)?;
    let folder = paths.data_dir();
    let path = folder.join("letter.png");
    if fs::read(&path).ok().as_deref() != Some(PICTURE) {
        fs::create_dir_all(folder)?;
        fs::write(&path, PICTURE)?;
    }
    Ok(path)
}
