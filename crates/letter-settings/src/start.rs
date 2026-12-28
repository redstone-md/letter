use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Where the counting begins for somebody who came with thousands of unread
/// messages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct StartSettings {
    /// Unread mail from before this day is kept but not counted. `None` counts
    /// everything.
    pub date: Option<NaiveDate>,
    /// The first look still stands in place of Now.
    pub first_look: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn a_day_can_be_written_by_hand() {
        let text = "[start]\ndate = \"2026-12-28\"\nfirst-look = true\n";
        let settings: Settings = toml::from_str(text).expect("settings");
        assert_eq!(settings.start.date, NaiveDate::from_ymd_opt(2026, 12, 28));
        let written = toml::to_string(&settings).expect("text");
        assert_eq!(toml::from_str::<Settings>(&written).ok(), Some(settings));
    }
}
