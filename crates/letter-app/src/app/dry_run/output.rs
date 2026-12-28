//! The file of the report.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use chrono::Local;
use letter_core::AppPaths;

#[derive(Debug, Clone)]
pub struct Output(PathBuf);

impl Output {
    pub fn new(chosen: Option<PathBuf>) -> Self {
        Self(chosen.unwrap_or_else(|| {
            let name = Local::now().format("letter-dry-run-%Y-%m-%d-%H%M.html");
            AppPaths::downloads_dir().join(name.to_string())
        }))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Replaces the file at once, because a browser may be reading it.
    pub fn write(&self, page: &str) -> io::Result<()> {
        if let Some(folder) = self.0.parent() {
            fs::create_dir_all(folder)?;
        }
        let next = self.0.with_extension("part");
        fs::write(&next, page)?;
        fs::rename(&next, &self.0)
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
        let opened = Command::new(opener)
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
