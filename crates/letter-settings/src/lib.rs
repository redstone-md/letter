//! User preferences and themes, both plain TOML the user can edit.

mod settings;
mod theme;

pub use settings::{Appearance, Density, MailMode, ModuleSettings, Settings, SpamSettings};
pub use theme::{HexColor, Theme, ThemeCatalog, ThemeError, ThemeKind};
