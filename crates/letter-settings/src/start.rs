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
    /// The day on which the first look took the place of Now; `None` when it is
    /// over. Until the user decides, old mail is measured against this day.
    pub first_look: Option<NaiveDate>,
    /// The user said during the setting up that everything counts. The first
    /// look goes on without asking again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub counts_all: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn a_day_can_be_written_by_hand() {
        let text = "[start]\ndate = \"2026-12-28\"\nfirst-look = \"2026-12-27\"\n";
        let settings: Settings = toml::from_str(text).expect("settings");
        assert_eq!(settings.start.date, NaiveDate::from_ymd_opt(2026, 12, 28));
        let written = toml::to_string(&settings).expect("text");
        assert_eq!(toml::from_str::<Settings>(&written).ok(), Some(settings));
    }
}
