use std::path::{Path, PathBuf};

use directories::{ProjectDirs, UserDirs};
use thiserror::Error;

/// Overrides every application directory, for portable installs and tests.
const HOME_VARIABLE: &str = "LETTER_HOME";

#[derive(Debug, Error)]
pub enum PathsError {
    #[error("the operating system did not report a home directory")]
    NoHomeDirectory,
}

/// Where Letter keeps its configuration and its mail.
#[derive(Debug, Clone)]
pub struct AppPaths {
    config: PathBuf,
    data: PathBuf,
}

impl AppPaths {
    /// Uses `LETTER_HOME` when set, otherwise the platform's directories.
    pub fn discover() -> Result<Self, PathsError> {
        if let Some(home) = std::env::var_os(HOME_VARIABLE) {
            return Ok(Self::rooted(Path::new(&home)));
        }
        let project =
            ProjectDirs::from("md", "Redstone", "Letter").ok_or(PathsError::NoHomeDirectory)?;
        Ok(Self {
            config: project.config_dir().to_path_buf(),
            data: project.data_local_dir().to_path_buf(),
        })
    }

    /// Whether this start uses directories of its own, which another start
    /// would not find.
    pub fn is_portable() -> bool {
        std::env::var_os(HOME_VARIABLE).is_some()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data
    }

    pub fn rooted(root: &Path) -> Self {
        Self {
            config: root.join("config"),
            data: root.join("data"),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.toml")
    }

    pub fn accounts_file(&self) -> PathBuf {
        self.config.join("accounts.toml")
    }

    /// Texts the user writes again and again.
    pub fn replies_file(&self) -> PathBuf {
        self.config.join("replies.toml")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.config.join("themes")
    }

    pub fn modules_dir(&self) -> PathBuf {
        self.config.join("modules")
    }

    pub fn mail_database(&self) -> PathBuf {
        self.data.join("mail.sqlite3")
    }

    /// Cases, decisions and everything else that exists nowhere else.
    pub fn work_database(&self) -> PathBuf {
        self.data.join("work.sqlite3")
    }

    /// Daily copies of `work_database`.
    pub fn work_copies_dir(&self) -> PathBuf {
        self.data.join("copies")
    }

    /// Where a dry run keeps its own copy of the mail while it lasts.
    pub fn dry_run_dir(&self) -> PathBuf {
        self.data.join("dry-run")
    }

    /// Attachments handed to other programs.
    pub fn opened_files_dir(&self) -> PathBuf {
        self.data.join("opened")
    }

    /// What Letter knows about its newest version, and the file of it.
    pub fn updates_dir(&self) -> PathBuf {
        self.data.join("updates")
    }

    /// The languages that translate mail on this computer.
    pub fn translation_dir(&self) -> PathBuf {
        self.data.join("translation")
    }

    /// The user's own folder for downloads.
    pub fn downloads_dir() -> PathBuf {
        UserDirs::new()
            .and_then(|user| {
                let downloads = user.download_dir().map(Path::to_path_buf);
                downloads.or_else(|| Some(user.home_dir().to_path_buf()))
            })
            .unwrap_or_else(std::env::temp_dir)
    }

    pub fn spam_model(&self) -> PathBuf {
        self.data.join("spam.toml")
    }
}
