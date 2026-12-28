use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// What `letter mcp` hands to AI programs. Nothing is chosen at first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ProgramSettings {
    /// Main addresses of the accounts that programs may read, lowercase.
    pub accounts: BTreeSet<String>,
    /// Also mail with codes and about sign-ins.
    pub security_mail: bool,
}
