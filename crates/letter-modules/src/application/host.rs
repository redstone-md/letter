use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::PathBuf,
    sync::{Arc, PoisonError, RwLock},
};

use letter_mail::Message;

use crate::{
    domain::{
        error::ModuleError,
        manifest::ModuleManifest,
        module::{Module, ModuleInput},
    },
    external::McpModule,
};

const MANIFEST_FILE: &str = "module.toml";

#[derive(Default)]
struct Catalog {
    external: BTreeMap<String, Arc<McpModule>>,
    problems: Vec<String>,
}

/// Finds modules, and runs those the user enabled.
pub struct ModuleHost {
    directory: PathBuf,
    builtin: Vec<Arc<dyn Module>>,
    catalog: RwLock<Catalog>,
    enabled: RwLock<BTreeSet<String>>,
}

impl ModuleHost {
    pub fn new(
        directory: impl Into<PathBuf>,
        builtin: Vec<Arc<dyn Module>>,
        enabled: BTreeSet<String>,
    ) -> Self {
        let host = Self {
            directory: directory.into(),
            builtin,
            catalog: RwLock::default(),
            enabled: RwLock::new(enabled),
        };
        host.rescan();
        host
    }

    /// Reads the modules directory again. Modules whose manifest did not
    /// change keep their running process.
    pub fn rescan(&self) {
        let mut found = Catalog::default();
        let mut previous = {
            let mut catalog = self.catalog.write().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut catalog.external)
        };
        for result in self.read_directory() {
            match result {
                Ok(module) => {
                    let id = module.manifest().id.clone();
                    let taken = found.external.contains_key(&id)
                        || self.builtin.iter().any(|known| known.manifest().id == id);
                    if taken {
                        found
                            .problems
                            .push(format!("{id}: the id is already in use"));
                        continue;
                    }
                    let kept = previous
                        .remove(&id)
                        .filter(|known| known.manifest() == module.manifest())
                        .unwrap_or_else(|| Arc::new(module));
                    found.external.insert(id, kept);
                }
                Err(error) => found.problems.push(error.to_string()),
            }
        }
        *self.catalog.write().unwrap_or_else(PoisonError::into_inner) = found;
    }

    fn read_directory(&self) -> Vec<Result<McpModule, ModuleError>> {
        let entries = match fs::read_dir(&self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
            Err(source) => {
                return vec![Err(ModuleError::Io {
                    path: self.directory.clone(),
                    source,
                })];
            }
        };
        entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.join(MANIFEST_FILE).is_file())
            .map(|directory| {
                let path = directory.join(MANIFEST_FILE);
                let text = fs::read_to_string(&path).map_err(|source| ModuleError::Io {
                    path: path.clone(),
                    source,
                })?;
                let manifest = ModuleManifest::parse(&path, &text)?;
                Ok(McpModule::new(manifest, directory))
            })
            .collect()
    }

    pub fn manifests(&self) -> Vec<ModuleManifest> {
        self.modules()
            .iter()
            .map(|module| module.manifest().clone())
            .collect()
    }

    /// Module directories that could not be loaded, with the reason.
    pub fn problems(&self) -> Vec<String> {
        self.catalog
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .problems
            .clone()
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(id)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) {
        let mut ids = self.enabled.write().unwrap_or_else(PoisonError::into_inner);
        if enabled {
            ids.insert(id.to_owned());
        } else {
            ids.remove(id);
        }
    }

    /// Runs an action on a message, sharing only what the manifest declares.
    pub async fn run(
        &self,
        module_id: &str,
        action_id: &str,
        message: &Message,
    ) -> Result<String, ModuleError> {
        let module = self
            .modules()
            .into_iter()
            .find(|module| module.manifest().id == module_id)
            .filter(|_| self.is_enabled(module_id))
            .ok_or_else(|| ModuleError::NotEnabled(module_id.to_owned()))?;
        let action = module
            .manifest()
            .action(action_id)
            .cloned()
            .ok_or_else(|| ModuleError::UnknownAction {
                module: module_id.to_owned(),
                action: action_id.to_owned(),
            })?;
        let input = ModuleInput::permitted(message, module.manifest());
        module.run(&action, input).await
    }

    fn modules(&self) -> Vec<Arc<dyn Module>> {
        let catalog = self.catalog.read().unwrap_or_else(PoisonError::into_inner);
        let external = catalog
            .external
            .values()
            .map(|module| Arc::clone(module) as Arc<dyn Module>);
        self.builtin.iter().cloned().chain(external).collect()
    }
}
