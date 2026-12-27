use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

use super::error::ModuleError;

/// What a module asks to see or do. Letter shares nothing beyond this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// Sender, subject and date of the open message.
    ReadHeaders,
    /// Text of the open message.
    ReadBody,
    /// Declares that message data may leave the computer.
    Network,
}

/// Where the text returned by an action goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionResult {
    /// Shown next to the message.
    #[default]
    Text,
    /// Placed in the reply field. The user still presses Send.
    Reply,
}

/// A button the module adds to an open message.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ModuleAction {
    pub id: String,
    pub title: String,
    /// The MCP tool to call. Defaults to the action's id.
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub result: ActionResult,
    /// Fixed arguments passed along with the message.
    #[serde(default)]
    pub arguments: BTreeMap<String, String>,
}

/// How to start the module's MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RuntimeSpec {
    /// A program on `PATH`, or a path starting with `./` inside the module.
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// The contents of `module.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ModuleManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub actions: Vec<ModuleAction>,
    /// `None` for modules built into Letter.
    #[serde(default)]
    pub runtime: Option<RuntimeSpec>,
}

impl ModuleManifest {
    pub fn parse(path: &Path, text: &str) -> Result<Self, ModuleError> {
        let invalid = |reason: String| ModuleError::Manifest {
            path: path.to_owned(),
            reason,
        };
        let manifest: Self = toml::from_str(text).map_err(|error| invalid(error.to_string()))?;
        let valid_id = !manifest.id.is_empty()
            && manifest
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !valid_id {
            return Err(invalid(
                "id may hold lowercase letters, digits and hyphens".into(),
            ));
        }
        if manifest.runtime.is_none() {
            return Err(invalid("[runtime] is missing".into()));
        }
        Ok(manifest)
    }

    pub fn allows(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    pub fn action(&self, id: &str) -> Option<&ModuleAction> {
        self.actions.iter().find(|action| action.id == id)
    }
}
