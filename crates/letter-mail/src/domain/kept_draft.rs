use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A message that is being written, as its fields hold it. It lives on this
/// computer only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptDraft {
    /// The own address it leaves from; empty before one was chosen.
    pub from: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<PathBuf>,
}

impl KeptDraft {
    /// Whether the user put anything into it.
    pub fn is_empty(&self) -> bool {
        let fields = [&self.to, &self.cc, &self.subject, &self.body];
        fields.iter().all(|field| field.trim().is_empty()) && self.files.is_empty()
    }
}

/// A draft under its name in the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDraft {
    pub id: i64,
    pub changed_at: DateTime<Utc>,
    pub draft: KeptDraft,
}
