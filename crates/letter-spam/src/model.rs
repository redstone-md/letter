use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TokenCount {
    pub spam: u32,
    pub wanted: u32,
}

/// What the classifier has learned. Saved between runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpamModel {
    #[serde(default)]
    pub(crate) spam_messages: u32,
    #[serde(default)]
    pub(crate) wanted_messages: u32,
    #[serde(default)]
    pub(crate) tokens: BTreeMap<String, TokenCount>,
}
