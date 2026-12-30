use serde::{Deserialize, Serialize};

/// Whether and where Letter asks for a newer version of itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct UpdateSettings {
    /// The folder on the internet that holds the releases. While it is `None`,
    /// Letter has nobody to ask and does not offer it either.
    pub address: Option<String>,
    /// The answer to "Ask once a day for a new version?". `None` until the user
    /// gave one; Letter asks no server before.
    pub daily: Option<bool>,
}

#[cfg(test)]
mod tests {
    use crate::Settings;

    #[test]
    fn nobody_is_asked_until_the_user_says_so() {
        let settings: Settings = toml::from_str("").expect("settings");
        assert_eq!(settings.updates.address, None);
        assert_eq!(settings.updates.daily, None);

        let text = "[updates]\naddress = \"https://example.com/letter/\"\ndaily = false\n";
        let settings: Settings = toml::from_str(text).expect("settings");
        assert_eq!(settings.updates.daily, Some(false));
        let written = toml::to_string(&settings).expect("text");
        assert_eq!(toml::from_str::<Settings>(&written).ok(), Some(settings));
    }
}
