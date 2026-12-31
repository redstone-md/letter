//! The file of the report.

use std::{
    fs, io,
    path::{self, Path, PathBuf},
    process::{Command, Stdio},
};

use chrono::Local;
use letter_core::{AppPaths, past_readers};

#[derive(Debug, Clone)]
pub struct Output(PathBuf);

impl Output {
    pub fn new(chosen: Option<PathBuf>) -> Self {
        let folder = match chosen {
            // The file manager of Windows opens only a full path.
            Some(file) if !file.is_dir() => return Self(path::absolute(&file).unwrap_or(file)),
            Some(folder) => folder,
            None => AppPaths::downloads_dir(),
        };
        let name = Local::now().format("letter-dry-run-%Y-%m-%d-%H%M.html");
        Self(folder.join(name.to_string()))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Replaces the file at once, because a browser may be reading it.
    pub fn write(&self, page: &str) -> io::Result<()> {
        if let Some(folder) = self.0.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut next = self.0.clone().into_os_string();
        // Added, so that it is no file of the user with another ending.
        next.push(".part");
        fs::write(&next, page)?;
        past_readers(|| fs::rename(&next, &self.0))
    }

    /// Shows the report in the browser. Without one, the path was told.
    pub fn open(&self) {
        let opener = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let mut command = Command::new(opener);
        // A browser that starts here must outlive Ctrl+C in the terminal.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let opened = command
            .arg(&self.0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Err(error) = opened {
            tracing::debug!(%error, "the report was not opened");
        }
    }
}
