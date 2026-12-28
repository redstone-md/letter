use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SendingSettings {
    /// So long a letter waits after "Send" and can be taken back.
    pub undo_seconds: u32,
}

impl SendingSettings {
    /// What the settings page offers, in seconds.
    pub const CHOICES: [u32; 5] = [0, 5, 10, 20, 30];

    /// Never longer than the longest choice: what waits longer than that counts
    /// as planned for later.
    pub fn undo_time(self) -> Duration {
        let longest = Self::CHOICES.into_iter().max().unwrap_or_default();
        Duration::from_secs(self.undo_seconds.min(longest).into())
    }
}

impl Default for SendingSettings {
    fn default() -> Self {
        Self { undo_seconds: 10 }
    }
}
