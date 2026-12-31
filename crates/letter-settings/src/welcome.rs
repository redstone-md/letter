use serde::{Deserialize, Serialize};

/// The pages of the setting up, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SetupStep {
    /// Which mailboxes to read.
    Mail,
    /// From which day unread mail counts.
    Start,
    Alerts,
    /// Whether Letter goes on without its window.
    Watch,
}

/// What somebody has seen of the first minutes. Nothing is written for those
/// who came before there was a welcome.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct WelcomeSettings {
    /// The intro was seen or skipped. It never plays by itself again.
    #[serde(skip_serializing_if = "is_false")]
    pub intro: bool,
    /// Where the setting up was left; `None` when it is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<SetupStep>,
    /// The tour was taken, left or not wanted.
    #[serde(skip_serializing_if = "is_false")]
    pub tour: bool,
}

impl WelcomeSettings {
    pub(crate) fn is_untouched(&self) -> bool {
        *self == Self::default()
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde asks with a reference"
)]
fn is_false(value: &bool) -> bool {
    !value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn only_what_happened_is_written() {
        let mut settings = Settings::default();
        let written = |settings: &Settings| toml::to_string(settings).expect("text");
        assert!(!written(&settings).contains("welcome"));

        settings.welcome.step = Some(SetupStep::Alerts);
        let text = written(&settings);
        assert!(text.contains("[welcome]\nstep = \"alerts\"\n"), "{text}");
        assert!(!text.contains("intro"));
        assert_eq!(toml::from_str::<Settings>(&text).ok(), Some(settings));
    }
}
