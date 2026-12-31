use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    data::DataSettings, notifications::NotificationSettings, programs::ProgramSettings,
    reading::ReadingSettings, sending::SendingSettings, start::StartSettings,
    updates::UpdateSettings, welcome::WelcomeSettings,
};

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
    #[default]
    Compact,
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

/// How new messages begin, and what happens after them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct WritingSettings {
    /// The own address they leave from when nothing better is known. `None`
    /// stands for the first account.
    pub main_address: Option<String>,
    /// Answers carry the signature too.
    pub signs_answers: bool,
    /// A question to one person comes back when nobody answers it, unless the
    /// user says otherwise.
    pub awaits_answers: bool,
}

impl Default for WritingSettings {
    fn default() -> Self {
        Self {
            main_address: None,
            signs_answers: true,
            awaits_answers: true,
        }
    }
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
    /// Leaves only the numbers of the shelf below Now.
    pub folded_shelf: bool,
    /// The list of all accounts shows quiet mail one by one instead of as one
    /// line for each day.
    pub shows_quiet: bool,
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
            folded_shelf: false,
            shows_quiet: false,
            animations: true,
            font_size: 14.0,
            language: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SpamSettings {
    /// Earlier versions moved suspected spam by themselves. Nothing does so any
    /// more; it is read once, to tell those who had it, and never written.
    #[serde(skip_serializing)]
    pub move_automatically: bool,
    /// From this score on, mail counts as spam for the rules.
    pub threshold: f32,
}

impl Default for SpamSettings {
    fn default() -> Self {
        Self {
            move_automatically: false,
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

/// Pictures that a message fetches from the internet. Fetching them tells the
/// sender when and where the message was opened.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct PictureSettings {
    pub show_always: bool,
    /// Addresses whose pictures are shown without asking.
    pub trusted_senders: BTreeSet<String>,
}

impl PictureSettings {
    pub fn trust(&mut self, sender: &str) {
        self.trusted_senders.insert(sender.to_lowercase());
    }

    pub fn allows(&self, sender: &str) -> bool {
        self.show_always || self.trusted_senders.contains(&sender.to_lowercase())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SignInSettings {
    /// The id under which Letter is registered with Microsoft. Empty means the
    /// one Letter was built with.
    pub microsoft_client_id: String,
    /// The same for Google, which adds a secret that it does not treat as one.
    pub google_client_id: String,
    pub google_client_secret: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub mode: MailMode,
    /// Lets `letter mcp` serve mail to AI clients on this computer.
    pub mcp_server: bool,
    /// What it serves, once it is switched on.
    pub programs: ProgramSettings,
    pub appearance: Appearance,
    pub spam: SpamSettings,
    pub reading: ReadingSettings,
    pub pictures: PictureSettings,
    pub modules: ModuleSettings,
    pub sign_in: SignInSettings,
    pub notifications: NotificationSettings,
    pub start: StartSettings,
    pub writing: WritingSettings,
    pub sending: SendingSettings,
    pub data: DataSettings,
    pub updates: UpdateSettings,
    #[serde(skip_serializing_if = "WelcomeSettings::is_untouched")]
    pub welcome: WelcomeSettings,
}
