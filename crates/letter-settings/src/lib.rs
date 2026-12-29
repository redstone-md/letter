//! User preferences and themes, both plain TOML the user can edit.

mod data;
mod notifications;
mod programs;
mod reading;
mod sending;
mod settings;
mod start;
mod theme;
mod updates;

pub use data::DataSettings;
pub use notifications::{ClockTime, InvalidClockTime, NotificationSettings, QuietHours};
pub use programs::ProgramSettings;
pub use reading::ReadingSettings;
pub use sending::SendingSettings;
pub use settings::{
    Appearance, Density, Layout, MailMode, ModuleSettings, PictureSettings, Settings,
    SignInSettings, SpamSettings, WritingSettings,
};
pub use start::StartSettings;
pub use theme::{HexColor, Theme, ThemeCatalog, ThemeError, ThemeKind};
pub use updates::UpdateSettings;
