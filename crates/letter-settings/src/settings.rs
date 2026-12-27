use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MailMode {
    #[default]
    Mail,
    Messenger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
}

/// Where a message opens in the mail view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Over a list as wide as the window.
    #[default]
    List,
    /// Next to a narrow list.
    Split,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Appearance {
    /// Id of a built-in theme or of a file in the themes directory.
    pub theme: String,
    pub density: Density,
    pub layout: Layout,
    /// Shows only the icons of the sidebar.
    pub narrow_sidebar: bool,
    pub animations: bool,
    pub font_size: f32,
    /// `None` follows the operating system.
    pub language: Option<String>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "airmail".into(),
            density: Density::default(),
            layout: Layout::default(),
            narrow_sidebar: false,
            animations: true,
            font_size: 14.0,
            language: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SpamSettings {
    /// Moves suspected spam out of the inbox. Off means it is only marked.
    pub move_automatically: bool,
    pub threshold: f32,
}

impl Default for SpamSettings {
    fn default() -> Self {
        Self {
            move_automatically: true,
            threshold: 0.95,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ModuleSettings {
    /// Modules run only after the user enables them.
    pub enabled: BTreeSet<String>,
    /// Free-form options, by module id.
    pub options: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub mode: MailMode,
    /// Lets `letter mcp` serve mail to AI clients on this computer.
    pub mcp_server: bool,
    pub appearance: Appearance,
    pub spam: SpamSettings,
    pub modules: ModuleSettings,
}
