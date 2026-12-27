use std::{fs, path::Path};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::domain::error::ModuleError;

/// Reports changes in the modules directory until dropped.
pub struct ModuleWatcher {
    _watcher: RecommendedWatcher,
}

impl ModuleWatcher {
    /// Creates the directory if needed, so there is a place to drop modules.
    pub fn start(
        directory: &Path,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, ModuleError> {
        fs::create_dir_all(directory).map_err(|source| ModuleError::Io {
            path: directory.to_owned(),
            source,
        })?;
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                // Reading manifests raises access events of its own.
                if event.is_ok_and(|event| !event.kind.is_access()) {
                    on_change();
                }
            })?;
        watcher.watch(directory, RecursiveMode::Recursive)?;
        Ok(Self { _watcher: watcher })
    }
}
