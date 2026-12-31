//! What the settings are sorted into. One category is shown at a time.

use crate::shared::ui::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Category {
    #[default]
    General,
    Appearance,
    Reading,
    Writing,
    Alerts,
    Organisations,
    Sorting,
    Modules,
    Data,
    About,
}

impl Category {
    pub const ALL: [Self; 10] = [
        Self::General,
        Self::Appearance,
        Self::Reading,
        Self::Writing,
        Self::Alerts,
        Self::Organisations,
        Self::Sorting,
        Self::Modules,
        Self::Data,
        Self::About,
    ];

    /// The name of its text.
    pub const fn title(self) -> &'static str {
        match self {
            Self::General => "settings.general",
            Self::Appearance => "settings.appearance",
            Self::Reading => "settings.reading",
            Self::Writing => "sending.title",
            Self::Alerts => "notifications.title",
            Self::Organisations => "notifications.organisations",
            Self::Sorting => "settings.sorting",
            Self::Modules => "modules.title",
            Self::Data => "data.title",
            Self::About => "about.title",
        }
    }

    pub const fn symbol(self) -> IconName {
        match self {
            Self::General => IconName::Settings,
            Self::Appearance => IconName::Design,
            Self::Reading => IconName::MailOpen,
            Self::Writing => IconName::Send,
            Self::Alerts => IconName::Megaphone,
            Self::Organisations => IconName::Money,
            Self::Sorting => IconName::Inbox,
            Self::Modules => IconName::Layers,
            Self::Data => IconName::Folder,
            Self::About => IconName::Info,
        }
    }
}
