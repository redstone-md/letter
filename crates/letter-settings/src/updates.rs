use serde::{Deserialize, Serialize};

/// Whether Letter looks for a newer version of itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct UpdateSettings {
    /// Asks GitHub once a day.
    pub daily: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { daily: true }
    }
}

#[cfg(test)]
mod tests {
    use crate::Settings;

    #[test]
    fn who_said_no_to_an_earlier_version_is_heard() {
        let daily = |text: &str| {
            let settings: Settings = toml::from_str(text).expect("settings");
            settings.updates.daily
        };
        assert!(daily(""));
        assert!(!daily("[updates]\ndaily = false\n"));
        // The address of an earlier version means nothing any more.
        assert!(daily(
            "[updates]\naddress = \"https://example.com/letter/\"\n"
        ));
    }
}
