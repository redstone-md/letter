use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Where the data of this computer goes. It says nothing to another one, so an
/// import leaves it alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DataSettings {
    /// A folder that gets a copy of everything once a day, for example one that
    /// is synchronised. `None` writes none.
    pub copy_folder: Option<PathBuf>,
}
